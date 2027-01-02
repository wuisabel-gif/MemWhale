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

#[test]
fn import_preview_discovers_sources_without_creating_a_store() {
    let home = std::env::temp_dir().join(format!("mw-preview-fresh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let folder = home.join(".claude/projects/demo");
    std::fs::create_dir_all(&folder).unwrap();
    let source = folder.join("a.jsonl");
    let line =
        r#"{"type":"user","message":{"role":"user","content":"I prefer small pull requests."}}"#;
    std::fs::write(&source, line).unwrap();
    let (ok, out) = mw(&home, &["knowledge", "import", "--dry-run"]);
    assert!(
        ok && out.contains("1 new statement(s) would enter review"),
        "{out}"
    );
    assert!(!out.contains("small pull requests"));
    assert_eq!(std::fs::read_to_string(&source).unwrap(), line);
    let (ok, _) = mw(
        &home,
        &[
            "knowledge",
            "import",
            "--dry-run",
            home.join("absent").to_str().unwrap(),
        ],
    );
    assert!(!ok);
    assert!(!home.join("data").exists());
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn import_preview_counts_match_import_without_changing_review_history() {
    let home = std::env::temp_dir().join(format!("mw-preview-known-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let source = home.join("a.jsonl");
    let path = source.to_str().unwrap();
    let line = |text: &str| {
        serde_json::json!({"type":"user","message":{"role":"user","content":text}}).to_string()
    };
    let rejected = line("I prefer small pull requests.");
    std::fs::write(&source, &rejected).unwrap();
    assert!(mw(&home, &["knowledge", "import", path]).0);
    assert!(mw(&home, &["knowledge", "reject", "all"]).0);
    assert!(mw(&home, &["knowledge", "add", "I prefer black coffee."]).0);
    let new = line("I work at a robotics lab.");
    let input = [
        rejected,
        line("I prefer black coffee."),
        new.clone(),
        new,
        line("I always use Authorization: Bearer sk-abcdef1234567890abcdef for the API"),
    ]
    .join("\n");
    std::fs::write(&source, &input).unwrap();
    let damaged = home.join("bad.zip");
    std::fs::write(&damaged, "damaged").unwrap();
    let bad = damaged.to_str().unwrap();
    let db = home.join("data/memorywhale.sqlite3");
    let before = std::fs::read(&db).unwrap();
    let (ok, preview) = mw(&home, &["knowledge", "import", path, "--dry-run", bad]);
    assert!(
        ok && preview.contains("1 new statement(s) would enter review"),
        "{preview}"
    );
    let counts = "3 already known; 1 skipped as secret-shaped; 1 file(s) unreadable";
    assert!(preview.contains(counts), "{preview}");
    assert!(!preview.contains("robotics") && !preview.contains("abcdef"));
    assert_eq!(std::fs::read(&db).unwrap(), before);
    assert_eq!(std::fs::read_to_string(&source).unwrap(), input);
    assert_eq!(std::fs::read_to_string(&damaged).unwrap(), "damaged");
    assert!(mw(&home, &["knowledge", "pending"])
        .1
        .contains("no statements"));
    let (ok, real) = mw(&home, &["knowledge", "import", path, bad]);
    assert!(
        ok && real.contains(counts) && real.contains("1 new statement(s) are waiting"),
        "{real}"
    );
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn import_preview_does_not_replace_unreadable_history() {
    let home = std::env::temp_dir().join(format!("mw-preview-broken-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("data")).unwrap();
    let db = home.join("data/memorywhale.sqlite3");
    std::fs::write(&db, b"damaged store").unwrap();
    let (ok, _) = mw(&home, &["knowledge", "import", "--dry-run"]);
    assert!(!ok);
    assert_eq!(std::fs::read(&db).unwrap(), b"damaged store");
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn an_export_leaves_unsupported_file_encodings_alone() {
    let home = std::env::temp_dir().join(format!("mw-export-encoding-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    // What Windows PowerShell 5.1 writes for `'# Mine' > AGENTS.md`, and a
    // file saved as ANSI (Windows-1252) by an older editor.
    let utf16: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain(
            "# Mine\r\n\r\nKeep this line.\r\n"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        )
        .collect();
    let ansi = b"# Caf\xe9 rules\r\n\r\nKeep this line.\r\n";
    for (name, bytes) in [
        ("utf16.md", utf16.as_slice()),
        ("utf16-no-bom.md", &utf16[2..]),
        ("ansi.md", ansi),
    ] {
        let rules = home.join(name);
        std::fs::write(&rules, bytes).unwrap();
        let (ok, out) = mw(
            &home,
            &["knowledge", "export", "--into", rules.to_str().unwrap()],
        );
        assert!(!ok && out.contains("left alone"), "{name}: {out}");
        assert_eq!(std::fs::read(&rules).unwrap(), bytes, "{name}");
    }
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn an_export_leaves_files_with_broken_markers_alone() {
    let home = std::env::temp_dir().join(format!("mw-export-markers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let rules = home.join("AGENTS.md");
    let start = "<!-- memorywhale:knowledge:start (generated) -->";
    let end = "<!-- memorywhale:knowledge:end -->";
    let mine = format!("# Mine\n\n{start}\n- old\n\nMy notes.\n");
    for (document, reason) in [
        (mine.clone(), "no end marker"),
        (format!("{mine}{start}\n- new\n{end}\n"), "ambiguous"),
        (format!("{mine}{end}\nMore notes.\n{end}\n"), "ambiguous"),
        (format!("# Mine\n{end}\n"), "ambiguous"),
    ] {
        std::fs::write(&rules, &document).unwrap();
        let (ok, out) = mw(
            &home,
            &["knowledge", "export", "--into", rules.to_str().unwrap()],
        );
        assert!(!ok && out.contains(reason), "{document:?}: {out}");
        assert_eq!(std::fs::read(&rules).unwrap(), document.as_bytes());
    }
    let _ = std::fs::remove_dir_all(home);
}
