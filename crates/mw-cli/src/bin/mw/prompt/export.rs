use super::{model, personal, vocabulary, Term};
use memorywhale_cli::strip_terminal_controls;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Explanation {
    pub(super) title: String,
    pub(super) meaning: String,
    pub(super) example: Option<String>,
    #[serde(skip_deserializing)]
    diagram: Option<&'static str>,
}

fn offline(query: &str, personal: &[Term]) -> Result<Explanation, String> {
    let key = vocabulary::study_key(query);
    let mut matches = vocabulary::lookup(query, personal)
        .into_iter()
        .filter(|entry| {
            let term = vocabulary::study_key(&entry.term);
            vocabulary::study_key(&entry.original) == key
                || term == key
                || (vocabulary::starter(entry).is_some()
                    && term
                        .strip_suffix(&key)
                        .is_some_and(|prefix| prefix.ends_with(' ')))
        });
    let entry = matches.next().ok_or(
        "No matching offline term. Use --lookup to find a term, --teach to define one, or --model NAME for a question.",
    )?;
    if vocabulary::study_key(&entry.original) != key
        && vocabulary::study_key(&entry.term) != key
        && matches.any(|other| other.term != entry.term)
    {
        return Err("Several terms match. Use --lookup and choose one complete term.".into());
    }
    let starter = vocabulary::starter(entry).filter(|s| s.entry.meaning == entry.meaning);
    Ok(Explanation {
        title: entry.term.clone(),
        meaning: entry.meaning.clone(),
        example: starter.map(|s| s.sentence()),
        diagram: starter.and_then(|s| s.diagram),
    })
}

fn render(format: &str, lesson: &Explanation) -> Result<Vec<u8>, String> {
    for (label, text, limit) in [
        ("title", Some(&lesson.title), 80),
        ("meaning", Some(&lesson.meaning), 240),
        ("example", lesson.example.as_ref(), 240),
    ] {
        let Some(text) = text else { continue };
        if text.trim().is_empty() || text.contains(char::is_control) || text.chars().count() > limit
        {
            return Err(format!(
                "Use a single line of 1 to {limit} characters for the {label}."
            ));
        }
    }
    let mut input = serde_json::json!(lesson);
    input["format"] = format.into();
    let python = if cfg!(windows) { "python" } else { "python3" };
    let mut child = Command::new(python)
        .args(["-I", "-X", "utf8", "-c", include_str!("render.py")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("explanation export requires Python 3 ({python}): {e}"))?;
    let sent = child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes());
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        let message = strip_terminal_controls(&String::from_utf8_lossy(&output.stderr));
        return Err(format!("cannot render explanation: {}", message.trim()));
    }
    sent.map_err(|e| e.to_string())?;
    if output.stdout.is_empty() {
        return Err("the explanation renderer returned an empty file".into());
    }
    Ok(output.stdout)
}

pub(super) fn save(file: &str, query: &str, name: Option<&str>) -> Result<(), String> {
    let path = Path::new(file);
    let format = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(format.as_str(), "png" | "mp4" | "pptx") {
        return Err(
            "choose a picture (.png), video (.mp4) or PowerPoint (.pptx) for --explain-to".into(),
        );
    }
    if path.try_exists().map_err(|e| e.to_string())? {
        return Err("output already exists. Choose a new file for --explain-to".into());
    }
    let lesson = match name {
        Some(name) => model::explain(name, query)?,
        None => offline(query, &personal::load()?)?,
    };
    let bytes = render(&format, &lesson)?;
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut out = options
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("cannot create explanation file: {e}"))?;
    if let Err(err) = out.write_all(&bytes) {
        drop(out);
        let _ = fs::remove_file(path);
        return Err(format!("cannot write explanation file: {err}"));
    }
    if name.is_some() {
        eprintln!(
            "mw: Review the explanation before sharing. Your local model can make factual errors."
        );
    }
    println!("{}", strip_terminal_controls(file));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_matches_a_term_or_phrase_and_preserves_the_language() {
        let lesson = offline("Wireframe", &[]).unwrap();
        assert!(lesson.meaning.starts_with("A wireframe shows"));
        assert!(lesson.example.unwrap().contains("search bar"));
        let lesson = offline("把背景弄模糊", &[]).unwrap();
        assert_eq!(lesson.title, "让背景虚化");
        assert!(lesson.example.unwrap().contains("拍人像时"));
        assert_eq!(
            offline("próximos pasos", &[]).unwrap().title,
            "los próximos pasos"
        );
        assert!(offline("time", &[]).is_err());
        assert!(offline("frame", &[]).is_err());
    }

    #[test]
    fn saved_definition_takes_precedence_without_exporting_unrelated_examples() {
        let personal = [Term {
            original: "a rough drawing of the page layout".into(),
            term: "a page sketch".into(),
            meaning: "A draft of the page.".into(),
        }];
        let lesson = offline(&personal[0].original, &personal).unwrap();
        assert_eq!(lesson.meaning, "A draft of the page.");
        assert!(lesson.example.is_none());
    }
}
