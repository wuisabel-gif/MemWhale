//! `mw knowledge` end to end, through the binary, against a throwaway home.

use std::path::Path;
use std::process::Command;

fn mw(home: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .env("HOME", home)
        .env("MEMORYWHALE_DATA_DIR", home.join("data"))
        .args(args)
        .output()
        .expect("run mw");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn one_command_imports_then_review_decides_what_a_client_sees() {
    let home = std::env::temp_dir().join(format!("mw-knowledge-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".claude/projects/-w-alpha/memory")).unwrap();
    std::fs::create_dir_all(home.join("Downloads/chat-export")).unwrap();
    std::fs::write(
        home.join(".claude/projects/-w-alpha/a.jsonl"),
        r#"{"type":"user","sessionId":"s1","cwd":"/w/alpha","message":{"role":"user","content":"I prefer small pull requests."}}"#,
    )
    .unwrap();
    std::fs::write(
        home.join(".claude/projects/-w-alpha/memory/quotes.md"),
        "---\nname: quotes\ndescription: \"Use \\\"double\\\" quotes in docs\"\nmetadata:\n  type: feedback\n---\n",
    )
    .unwrap();
    std::fs::write(
        home.join("Downloads/chat-export/conversations.json"),
        r#"[{"conversation_id":"g1","mapping":{"a":{"message":{"author":{"role":"user"},"content":{"parts":["I work at a robotics lab."]}}}}}]"#,
    )
    .unwrap();

    // No arguments: every source under home.
    let (ok, out) = mw(&home, &["knowledge", "import"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("3 new statement(s) are waiting for review"),
        "{out}"
    );
    assert!(!out.contains("No ChatGPT or Claude chat export"), "{out}");

    // Nothing is shown to a client before review.
    let (_, out) = mw(&home, &["knowledge", "search"]);
    assert_eq!(out, "");
    let (_, pending) = mw(&home, &["knowledge", "pending"]);
    assert!(
        pending.contains("Use \"double\" quotes in docs"),
        "{pending}"
    );
    let id_of = |text: &str| -> String {
        let at = pending.find(text).unwrap();
        let line = pending[..at].lines().rev().nth(1).unwrap();
        line.trim_start_matches('#')
            .split_whitespace()
            .next()
            .unwrap()
            .to_string()
    };
    let (ok, _) = mw(
        &home,
        &["knowledge", "approve", &id_of("small pull requests")],
    );
    assert!(ok);
    let (ok, _) = mw(&home, &["knowledge", "keep", &id_of("robotics lab")]);
    assert!(ok);
    let (ok, out) = mw(&home, &["knowledge", "reject", "all"]);
    assert!(ok && out.contains("1 statement(s)"), "{out}");

    // The approved statement is exported; the private one only on request.
    let (_, pack) = mw(&home, &["knowledge", "export", "--client", "codex"]);
    assert!(
        pack.contains("small pull requests") && !pack.contains("robotics"),
        "{pack}"
    );
    assert!(
        pack.starts_with("<!-- memorywhale:knowledge:start"),
        "{pack}"
    );
    let (_, pack) = mw(&home, &["knowledge", "export", "--private"]);
    assert!(pack.contains("robotics"), "{pack}");

    // Written into an instruction file: my own lines stay, and a second
    // write replaces the block instead of adding another.
    let rules = home.join("AGENTS.md");
    std::fs::write(&rules, "# Mine\n\nKeep this line.\n").unwrap();
    for _ in 0..2 {
        let (ok, out) = mw(
            &home,
            &["knowledge", "export", "--into", rules.to_str().unwrap()],
        );
        assert!(ok, "{out}");
    }
    let written = std::fs::read_to_string(&rules).unwrap();
    assert!(
        written.starts_with("# Mine\n\nKeep this line.\n"),
        "{written}"
    );
    assert_eq!(
        written.matches("memorywhale:knowledge:start").count(),
        1,
        "{written}"
    );
    assert!(written.contains("small pull requests"), "{written}");

    // Importing again proposes nothing, the rejected statement included.
    let (_, out) = mw(&home, &["knowledge", "import"]);
    assert!(out.contains("0 new statement(s)"), "{out}");

    let (ok, out) = mw(&home, &["knowledge"]);
    assert!(!ok && out.contains("usage: mw knowledge import"), "{out}");
    let (_, out) = mw(&home, &["knowledge", "doctor"]);
    assert!(out.contains("not a security boundary"), "{out}");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_compressed_codex_session_still_explains_how_to_import_chat_exports() {
    let home = std::env::temp_dir().join(format!("mw-knowledge-cli-zst-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let archived = home.join(".codex/archived_sessions");
    std::fs::create_dir_all(&archived).unwrap();
    let jsonl = concat!(
        r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"From now on prefer a compressed archive import."}]}}"#,
        "
",
    );
    std::fs::write(
        archived.join("rollout-archived.jsonl.zst"),
        zstd::encode_all(jsonl.as_bytes(), 3).unwrap(),
    )
    .unwrap();

    let (ok, out) = mw(&home, &["knowledge", "import"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("1 new statement(s) are waiting for review"),
        "{out}"
    );
    assert!(out.contains("No ChatGPT or Claude chat export"), "{out}");

    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_chat_export_zip_imports_without_unzip_on_path() {
    use std::io::Write;

    let home = std::env::temp_dir().join(format!("mw-knowledge-cli-zip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let downloads = home.join("Downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let mut zip =
        zip::ZipWriter::new(std::fs::File::create(downloads.join("chatgpt.zip")).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("export/conversations.json", options)
        .unwrap();
    zip.write_all(
        br#"[{"conversation_id":"g1","mapping":{"a":{"message":{"author":{"role":"user"},"content":{"parts":["I work at a robotics lab."]}}}}}]"#,
    )
    .unwrap();
    zip.start_file("export/user.json", options).unwrap();
    zip.write_all(b"{}").unwrap();
    zip.finish().unwrap();
    let corrupt = downloads.join("corrupt.zip");
    std::fs::write(&corrupt, b"PK\x03\x04 not really a zip").unwrap();
    // A PATH with nothing on it: no `unzip` to fall back on.
    let empty_path = home.join("empty-path");
    std::fs::create_dir_all(&empty_path).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_mw"))
            .env("HOME", &home)
            .env("MEMORYWHALE_DATA_DIR", home.join("data"))
            .env("PATH", &empty_path)
            .args(args)
            .output()
            .expect("run mw");
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };

    // Discovery finds the export zip and passes over the corrupt one.
    let (ok, out) = run(&["knowledge", "import"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("1 new statement(s) are waiting for review"),
        "{out}"
    );
    assert!(out.contains("0 file(s) unreadable"), "{out}");

    // Named directly, a corrupt zip is unreadable, not a failed import.
    let (ok, out) = run(&["knowledge", "import", corrupt.to_str().unwrap()]);
    assert!(ok, "{out}");
    assert!(out.contains("1 file(s) unreadable"), "{out}");

    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn an_uppercase_zip_extension_is_discovered_and_imported() {
    use std::io::Write;

    let home = std::env::temp_dir().join(format!("mw-knowledge-cli-upper-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let downloads = home.join("Downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(downloads.join("Export.ZIP")).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("export/conversations.json", options)
        .unwrap();
    zip.write_all(
        br#"[{"conversation_id":"g2","mapping":{"a":{"message":{"author":{"role":"user"},"content":{"parts":["I work at a robotics lab."]}}}}}]"#,
    )
    .unwrap();
    zip.finish().unwrap();
    let empty_path = home.join("empty-path");
    std::fs::create_dir_all(&empty_path).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .env("HOME", &home)
        .env("MEMORYWHALE_DATA_DIR", home.join("data"))
        .env("PATH", &empty_path)
        .args(["knowledge", "import"])
        .output()
        .expect("run mw");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains("1 new statement(s) are waiting for review"),
        "{text}"
    );

    let _ = std::fs::remove_dir_all(&home);
}

/// Writes a synthetic ChatGPT-style export archive to `path`.
fn write_export_zip(path: &Path, conversation_id: &str) {
    use std::io::Write;

    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("export/conversations.json", options)
        .unwrap();
    let body = format!(
        r#"[{{"conversation_id":"{conversation_id}","mapping":{{"a":{{"message":{{"author":{{"role":"user"}},"content":{{"parts":["I work at a robotics lab."]}}}}}}}}}}]"#
    );
    zip.write_all(body.as_bytes()).unwrap();
    zip.finish().unwrap();
}

/// Runs `mw knowledge import` with no arguments and an empty PATH.
fn import_with_empty_path(home: &Path) -> (bool, String) {
    let empty_path = home.join("empty-path");
    std::fs::create_dir_all(&empty_path).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .env("HOME", home)
        .env("MEMORYWHALE_DATA_DIR", home.join("data"))
        .env("PATH", &empty_path)
        .args(["knowledge", "import"])
        .output()
        .expect("run mw");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn a_mixed_case_zip_extension_is_discovered_and_imported() {
    let home = std::env::temp_dir().join(format!("mw-knowledge-cli-mixed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let downloads = home.join("Downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    write_export_zip(&downloads.join("Export.Zip"), "g3");

    let (ok, text) = import_with_empty_path(&home);
    assert!(ok, "{text}");
    assert!(
        text.contains("1 new statement(s) are waiting for review"),
        "{text}"
    );

    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_zip_bak_suffix_is_not_discovered_as_a_chat_export() {
    let home = std::env::temp_dir().join(format!("mw-knowledge-cli-bak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let downloads = home.join("Downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    write_export_zip(&downloads.join("Export.zip.bak"), "g4");

    let (_, text) = import_with_empty_path(&home);
    assert!(
        text.contains("No ChatGPT or Claude chat export was found"),
        "{text}"
    );
    assert!(
        text.contains("0 new statement(s) are waiting for review"),
        "{text}"
    );

    let _ = std::fs::remove_dir_all(&home);
}
