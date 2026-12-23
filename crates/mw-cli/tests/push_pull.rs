//! `mw push`, `mw pull`, `mw snapshot`, and importing a newer store, through
//! the binary. The "other machine" is a second data directory, reached by
//! stand-in `ssh` and `scp` programs placed first on `PATH`.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The other machine's snapshot is named to the second and lands in the one
/// `/tmp` these tests share, so tests that pull take turns.
static PULLING: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Machines {
    root: PathBuf,
}

impl Machines {
    /// `remote_version`: what the other machine answers to `mw --version`,
    /// or `None` to let its real `mw` answer.
    fn new(name: &str, remote_version: Option<&str>) -> Self {
        let root = std::env::temp_dir().join(format!("mw-push-pull-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["here", "there", "bin", "home", "tmp"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let bin_dir = Path::new(env!("CARGO_BIN_EXE_mw")).parent().unwrap();
        // With a pretend version, the other machine's `mw` is a stand-in that
        // answers `--version` and hands everything else to the real one. An
        // answer that is not a version means `mw` is not installed there.
        let mut remote_path = bin_dir.display().to_string();
        if let Some(text) = remote_version {
            let fake = root.join("there-bin");
            std::fs::create_dir_all(&fake).unwrap();
            let answer = if text.starts_with("mw ") {
                format!("echo '{text}'; exit 0")
            } else {
                format!("echo '{text}' >&2; exit 127")
            };
            let body = format!(
                "#!/bin/sh\ncase \"$1\" in --version) {answer};; esac\nexec '{}' \"$@\"\n",
                env!("CARGO_BIN_EXE_mw")
            );
            std::fs::write(fake.join("mw"), body).unwrap();
            std::fs::set_permissions(fake.join("mw"), std::fs::Permissions::from_mode(0o755))
                .unwrap();
            remote_path = format!("{}:{remote_path}", fake.display());
        }
        // ssh <host> <command>: run it here, as the other machine. Like a real
        // login shell on some machines, it prints a banner first.
        let ssh = format!(
            "#!/bin/sh\ncase \"$1\" in unreachable) exit 255;; esac\necho 'login banner: 3 HOUR TIME WARNING'\nMEMORYWHALE_DATA_DIR='{there}' PATH='{bin}':\"$PATH\" exec sh -c \"$2\"\n",
            there = root.join("there").display(),
            bin = remote_path,
        );
        // scp <from> <to>: either side may carry a `host:` prefix.
        let scp = "#!/bin/sh\nexec cp \"${1#*:}\" \"${2#*:}\"\n";
        for (name, body) in [("ssh", ssh.as_str()), ("scp", scp)] {
            let path = root.join("bin").join(name);
            std::fs::write(&path, body).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Self { root }
    }

    fn run(&self, machine: &str, exe: &str, args: &[&str]) -> (bool, String) {
        let path = format!(
            "{}:{}",
            self.root.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new(exe)
            .env("HOME", self.root.join("home"))
            .env("MEMORYWHALE_DATA_DIR", self.root.join(machine))
            // This machine's temporary files go somewhere other than the
            // `/tmp` the other machine uses, as they would on two computers.
            .env("TMPDIR", self.root.join("tmp"))
            .env("PATH", path)
            .args(args)
            .output()
            .expect("run");
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    }

    /// Replace the stand-in `ssh` with one that only notes that it was started.
    fn watch_ssh(&self) -> PathBuf {
        let ran = self.root.join("SSH_RAN");
        let body = format!("#!/bin/sh\ntouch '{}'\nexit 1\n", ran.display());
        std::fs::write(self.root.join("bin/ssh"), body).unwrap();
        ran
    }

    fn mw(&self, machine: &str, args: &[&str]) -> (bool, String) {
        self.run(machine, env!("CARGO_BIN_EXE_mw"), args)
    }

    /// Record one failed command on `machine`, with `marker` in its error.
    fn record(&self, machine: &str, marker: &str) {
        let cwd = self.root.join(machine);
        let (ok, out) = self.run(
            machine,
            env!("CARGO_BIN_EXE_mw-remember"),
            &[
                "--cwd",
                cwd.to_str().unwrap(),
                "--exit-code",
                "1",
                "--stderr",
                marker,
                "--",
                "make",
                "test",
            ],
        );
        assert!(ok, "{out}");
    }

    fn finds(&self, machine: &str, marker: &str) -> bool {
        self.mw(machine, &["search", marker]).1.contains("make")
    }
}

impl Drop for Machines {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn push_sends_memory_to_a_machine_that_is_at_least_as_new() {
    let m = Machines::new("push", None);
    m.record("here", "PUSHED_MARKER");
    assert!(!m.finds("there", "PUSHED_MARKER"));
    let (ok, out) = m.mw("here", &["push", "other"]);
    assert!(ok, "{out}");
    assert!(m.finds("there", "PUSHED_MARKER"));
}

#[test]
fn push_refuses_an_older_machine_before_sending_anything() {
    let m = Machines::new("push-old", Some("mw 0.1.0"));
    m.record("here", "NOT_SENT_MARKER");
    let (ok, out) = m.mw("here", &["push", "other"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("runs mw 0.1.0") && out.contains("Nothing was sent"),
        "{out}"
    );
    assert!(!m.finds("there", "NOT_SENT_MARKER"));

    // A machine that cannot say its version is refused the same way.
    let silent = Machines::new("push-silent", Some(""));
    silent.record("here", "NOT_SENT_MARKER");
    let (ok, out) = silent.mw("here", &["push", "other"]);
    assert!(
        !ok && out.contains("could not read the MemoryWhale version"),
        "{out}"
    );
}

#[test]
fn push_refuses_a_host_that_looks_like_an_option_before_starting_ssh() {
    let m = Machines::new("push-option", None);
    let ran = m.watch_ssh();
    for host in ["-oProxyCommand=x", ""] {
        let (ok, out) = m.mw("here", &["push", host]);
        assert!(!ran.exists(), "{host:?} started ssh: {out}");
        assert!(!ok && out.contains("needs an SSH host"), "{host:?}: {out}");
    }
}

#[test]
fn pull_copies_a_snapshot_the_other_machine_made_and_cleans_up() {
    let _one_pull = PULLING.lock().unwrap_or_else(|e| e.into_inner());
    let m = Machines::new("pull", None);
    m.record("there", "PULLED_MARKER");
    let (ok, out) = m.mw("here", &["pull", "other"]);
    assert!(ok, "{out}");
    assert!(out.contains("asking other for a snapshot"), "{out}");
    assert!(m.finds("here", "PULLED_MARKER"));
    let left: Vec<_> = std::fs::read_dir("/tmp")
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("mw-pull-"))
        .filter(|entry| {
            entry.metadata().is_ok_and(|meta| {
                meta.modified()
                    .is_ok_and(|at| at.elapsed().is_ok_and(|age| age.as_secs() < 60))
            })
        })
        .collect();
    assert!(
        left.is_empty(),
        "snapshot left on the other machine: {left:?}"
    );

    // Naming the file copies it as it is, and says what that risks.
    m.record("there", "SECOND_MARKER");
    let store = m.root.join("there/memorywhale.sqlite3");
    let (ok, out) = m.mw("here", &["pull", "other", store.to_str().unwrap()]);
    assert!(ok && out.contains("as it is"), "{out}");
}

#[test]
fn pull_refuses_a_host_that_looks_like_an_option_before_starting_ssh() {
    let m = Machines::new("pull-option", None);
    let ran = m.watch_ssh();
    for host in ["-oProxyCommand=x", ""] {
        let (ok, out) = m.mw("here", &["pull", host]);
        assert!(!ran.exists(), "{host:?} started ssh: {out}");
        assert!(!ok && out.contains("needs an SSH host"), "{host:?}: {out}");
    }
}

#[test]
fn snapshot_writes_a_readable_copy_and_never_overwrites() {
    let m = Machines::new("snapshot", None);
    m.record("here", "SNAPSHOT_MARKER");
    let file = m.root.join("copy.sqlite3");
    let (ok, out) = m.mw("here", &["snapshot", file.to_str().unwrap()]);
    assert!(ok, "{out}");
    let (ok, out) = m.mw("there", &["import", file.to_str().unwrap()]);
    assert!(ok, "{out}");
    assert!(m.finds("there", "SNAPSHOT_MARKER"));
    let (ok, out) = m.mw("here", &["snapshot", file.to_str().unwrap()]);
    assert!(!ok && out.contains("already exists"), "{out}");
}

#[test]
fn import_refuses_a_store_from_a_newer_memorywhale() {
    let m = Machines::new("newer", None);
    m.record("there", "FROM_THE_FUTURE");
    let file = m.root.join("future.sqlite3");
    let (ok, out) = m.mw("there", &["snapshot", file.to_str().unwrap()]);
    assert!(ok, "{out}");
    rusqlite::Connection::open(&file)
        .unwrap()
        .execute_batch("PRAGMA user_version = 9999;")
        .unwrap();
    let (ok, out) = m.mw("here", &["import", file.to_str().unwrap()]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("newer MemoryWhale") && out.contains("Nothing was imported"),
        "{out}"
    );
    assert!(!m.finds("here", "FROM_THE_FUTURE"));
}

#[test]
fn search_on_another_machine_shows_its_results_and_copies_nothing() {
    let m = Machines::new("search-on", None);
    m.record("there", "REMOTE_ONLY_MARKER");
    let store = m.root.join("there/memorywhale.sqlite3");
    let before = std::fs::read(&store).unwrap();

    let (ok, out) = m.mw("here", &["search", "--on", "other", "REMOTE_ONLY_MARKER"]);
    assert!(ok, "{out}");
    assert!(out.contains("results from other (mw "), "{out}");
    assert!(out.contains("make"), "{out}");

    // Nothing was merged here: this machine's store was never even created.
    assert!(!m.root.join("here/memorywhale.sqlite3").exists());
    assert_eq!(
        before,
        std::fs::read(&store).unwrap(),
        "remote store changed"
    );
}

#[test]
fn search_on_another_machine_cannot_run_part_of_the_query() {
    let m = Machines::new("search-hostile", None);
    m.record("there", "HOSTILE_MARKER");
    let dir = m.root.display().to_string();
    for query in [
        format!("x'; touch {dir}/RAN; echo '"),
        format!("x\"; touch {dir}/RAN; echo \""),
        format!("$(touch {dir}/RAN)"),
        format!("`touch {dir}/RAN`"),
        format!("x; touch {dir}/RAN"),
        format!("x\ntouch {dir}/RAN"),
        format!("x | touch {dir}/RAN && touch {dir}/RAN"),
    ] {
        let (_, out) = m.mw("here", &["search", "--on", "other", &query]);
        assert!(
            !m.root.join("RAN").exists(),
            "{query:?} ran a command: {out}"
        );
        assert!(out.contains("results from other"), "{query:?}: {out}");
    }
    // A host that looks like an option is refused before ssh starts.
    let (ok, out) = m.mw("here", &["search", "--on", "-oProxyCommand=x", "y"]);
    assert!(!ok && out.contains("needs an SSH host"), "{out}");
}

#[test]
fn search_on_a_machine_without_memorywhale_says_so() {
    let m = Machines::new("search-none", Some("sh: mw: command not found"));
    let (ok, out) = m.mw("here", &["search", "--on", "other", "anything"]);
    assert!(!ok && out.contains("did not answer there"), "{out}");
    assert!(!m.root.join("here/memorywhale.sqlite3").exists());

    let m = Machines::new("search-old", Some("mw 0.1.0"));
    let (ok, out) = m.mw("here", &["search", "--on", "other", "anything"]);
    assert!(ok && out.contains("older MemoryWhale"), "{out}");
}

#[test]
fn search_on_an_unreachable_machine_says_ssh_failed() {
    let m = Machines::new("search-unreachable", None);
    let (ok, out) = m.mw("here", &["search", "--on", "unreachable", "anything"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("ssh did not reach it") && !out.contains("did not answer there"),
        "{out}"
    );
    assert!(!m.root.join("here/memorywhale.sqlite3").exists());
}

#[test]
fn pull_brings_decided_knowledge_and_leaves_private_and_undecided_behind() {
    let _one_pull = PULLING.lock().unwrap_or_else(|e| e.into_inner());
    let m = Machines::new("knowledge", None);
    let add = |machine: &str, args: &[&str]| {
        let (ok, out) = m.mw(machine, &[&["knowledge", "add"], args].concat());
        assert!(ok, "{out}");
    };
    // There: one approved, one kept private, two rejected, one undecided.
    add("there", &["I prefer small pull requests"]);
    add("there", &["My desk is on the fourth floor", "--private"]);
    add("there", &["I prefer tabs in Makefiles"]);
    add("there", &["I always deploy on Fridays"]);
    let (ok, out) = m.mw("there", &["knowledge", "reject", "3", "4"]);
    assert!(ok, "{out}");
    let transcript = m.root.join("there-chat.jsonl");
    std::fs::write(
        &transcript,
        r#"{"type":"user","sessionId":"s1","cwd":"/w/alpha","message":{"role":"user","content":"I prefer short commit messages."}}"#,
    )
    .unwrap();
    let (ok, out) = m.mw(
        "there",
        &["knowledge", "import", transcript.to_str().unwrap()],
    );
    assert!(ok && out.contains("1 new statement(s)"), "{out}");
    // Here: the person approved something the other machine rejected.
    add("here", &["I prefer tabs in Makefiles"]);

    let (ok, out) = m.mw("here", &["pull", "other"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("2 statement(s) arrived as decided there (1 approved, 1 rejected, 0 archived); 1 already here"),
        "{out}"
    );

    // Approved there is usable here; the decision made here still stands.
    let (_, shown) = m.mw("here", &["knowledge", "search", "--private"]);
    assert!(shown.contains("small pull requests"), "{shown}");
    assert!(shown.contains("tabs in Makefiles"), "{shown}");
    // Rejected there is not usable here, private never came, undecided never came.
    assert!(!shown.contains("Fridays"), "{shown}");
    assert!(!shown.contains("fourth floor"), "{shown}");
    let (_, pending) = m.mw("here", &["knowledge", "pending"]);
    assert!(!pending.contains("short commit messages"), "{pending}");
    let (_, doctor) = m.mw("here", &["knowledge", "doctor"]);
    assert!(
        doctor.contains("2 approved") && doctor.contains("1 rejected"),
        "{doctor}"
    );

    // A rejection that arrived keeps the statement from being proposed here.
    let again = m.root.join("here-chat.jsonl");
    std::fs::write(
        &again,
        r#"{"type":"user","sessionId":"s2","cwd":"/w/alpha","message":{"role":"user","content":"I always deploy on Fridays."}}"#,
    )
    .unwrap();
    let (_, out) = m.mw("here", &["knowledge", "import", again.to_str().unwrap()]);
    assert!(out.contains("0 new statement(s)"), "{out}");

    // Pulling again changes nothing.
    let (ok, out) = m.mw("here", &["pull", "other"]);
    assert!(ok && out.contains("0 statement(s) arrived"), "{out}");
    let (_, doctor) = m.mw("here", &["knowledge", "doctor"]);
    assert!(
        doctor.contains("2 approved") && doctor.contains("1 rejected"),
        "{doctor}"
    );
}

#[test]
fn pull_from_a_store_without_knowledge_creates_no_knowledge_tables() {
    let _one_pull = PULLING.lock().unwrap_or_else(|e| e.into_inner());
    let m = Machines::new("plain", None);
    m.record("there", "PLAIN_MARKER");
    let (ok, out) = m.mw("here", &["pull", "other"]);
    assert!(ok && !out.contains("statement(s) arrived"), "{out}");
    let store = std::fs::read(m.root.join("here/memorywhale.sqlite3")).unwrap();
    assert!(!String::from_utf8_lossy(&store).contains("knowledge_memories"));
}

#[test]
fn project_transfer_filters_before_copy_and_preserves_scope() {
    let _guard = PULLING.lock().unwrap_or_else(|e| e.into_inner());
    for direction in ["push", "pull"] {
        let m = Machines::new(&format!("scoped-{direction}"), None);
        let (src, dst) = if direction == "push" {
            ("here", "there")
        } else {
            ("there", "here")
        };
        let db = |side: &str| m.root.join(side).join("memorywhale.sqlite3");
        m.record(src, "UNRELATED_SENTINEL");
        let c = memorywhale_cli::storage::open_path(&db(src)).unwrap();
        c.execute_batch("INSERT INTO command_runs(command,argv_json,notes,created_at) VALUES
          ('cargo','[]','project:app','one'), ('other','[]','project:apple UNRELATED_SENTINEL','two'),
          ('mixed','[]','project:app project:other UNRELATED_SENTINEL','three');
          INSERT INTO sessions(shell,project,started_at,transcript) VALUES ('sh','app','one','ok'),('sh','apple','two','UNRELATED_SENTINEL');
          INSERT INTO bookmarks(label,approved,created_at) VALUES ('project:app chosen',1,'one'),('project:app UNRELATED_SENTINEL',0,'two');").unwrap();
        for args in [
            vec![
                "knowledge",
                "add",
                "Use the shared configuration",
                "--project",
                "app",
            ],
            vec![
                "knowledge",
                "add",
                "UNRELATED_SENTINEL personal",
                "--project",
                "app",
                "--private",
            ],
            vec![
                "knowledge",
                "add",
                "UNRELATED_SENTINEL other",
                "--project",
                "apple",
            ],
            vec!["knowledge", "add", "UNRELATED_SENTINEL global"],
        ] {
            let (ok, out) = m.mw(src, &args);
            assert!(ok, "{out}");
        }
        let snapshot = m.root.join("filtered.sqlite3");
        let (ok, out) = m.mw(
            src,
            &["snapshot", snapshot.to_str().unwrap(), "project:app"],
        );
        assert!(ok, "{out}");
        assert!(!std::fs::read(&snapshot)
            .unwrap()
            .windows(b"UNRELATED_SENTINEL".len())
            .any(|s| s == b"UNRELATED_SENTINEL"));
        let (ok, out) = m.mw("here", &[direction, "other", "project:app"]);
        assert!(ok, "{out}");
        let dest = rusqlite::Connection::open(db(dst)).unwrap();
        for table in [
            "command_runs",
            "sessions",
            "bookmarks",
            "knowledge_memories",
        ] {
            assert_eq!(
                dest.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                1
            );
        }
        assert_eq!(
            dest.query_row("SELECT project FROM sessions", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "app"
        );
        let ran = m.watch_ssh();
        assert!(!m.mw("here", &[direction, "other", "project:app;bad"]).0);
        assert!(!ran.exists());
    }
}

#[test]
fn preview_push_never_connects_or_prints_contents() {
    let m = Machines::new("preview", None);
    m.record("here", "PRIVATE_PREVIEW_MARKER");
    let db = rusqlite::Connection::open(m.root.join("here/memorywhale.sqlite3")).unwrap();
    db.execute("UPDATE command_runs SET notes='project:atlas'", [])
        .unwrap();
    let ran = m.watch_ssh();
    for (args, expected) in [
        (vec!["push", "other", "--dry-run"], "command_runs: 1 rows"),
        (
            vec!["push", "other", "project:atlas", "--dry-run"],
            "source IDs: 1",
        ),
        (
            vec!["push", "other", "project:at", "--dry-run"],
            "command_runs: 0 rows",
        ),
    ] {
        let (ok, out) = m.mw("here", &args);
        assert!(
            ok && out.contains(expected) && !out.contains("PRIVATE_PREVIEW_MARKER"),
            "{out}"
        );
    }
    assert!(!ran.exists());
    assert!(!m.root.join("there/memorywhale.sqlite3").exists());
}
