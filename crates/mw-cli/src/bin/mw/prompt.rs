#[path = "prompt/export.rs"]
mod export;
#[path = "prompt/model.rs"]
mod model;
#[path = "prompt/personal.rs"]
mod personal;
#[path = "prompt/practice.rs"]
mod practice;
#[path = "prompt/vocabulary.rs"]
mod vocabulary;

use memorywhale_cli::{database_path, playbook, repository, storage, strip_terminal_controls};
use serde::Deserialize;
use std::io::{self, IsTerminal, Read};

#[derive(Debug, Clone, Deserialize)]
struct Term {
    original: String,
    term: String,
    meaning: String,
}

#[derive(Debug, Deserialize)]
struct Rewrite {
    prompt: String,
    vocabulary: Vec<Term>,
}

const USAGE: &str = "usage: mw prompt [--explain] [--examples] [--learn] [--model NAME] [--memory] [--] <text... | ->
       mw prompt --explain-to FILE [--model NAME] <topic... | ->
       mw prompt --lookup <query | --language CODE>
       mw prompt --practice [query | --language CODE]
       mw prompt --teach <phrase> <term> <meaning>
       mw prompt --vocabulary | --forget <phrase>";

pub(super) fn run(mut args: &[String]) -> Result<(), String> {
    match args {
        [flag] if flag == "-h" || flag == "--help" => {
            println!(
                "{USAGE}

Polish wording in the original language. Use - for stdin or -- before literal text.
  --explain     Show what changed and what the new terms mean on stderr.
  --explain-to FILE
                Save a picture (.png), silent video (.mp4) or editable PowerPoint
                (.pptx). Name a term or use --model NAME for a question.
                Try mw prompt --explain-to lesson.png wireframe
                Requires Python 3 with Pillow, plus python-pptx for PowerPoint
                or FFmpeg with libx264 for video.
  --examples    Include example sentences for known terms with the explanations.
  --learn       Confirm which terms to save. Pass the text as an argument.
  --lookup      Find phrases, terms and definitions in your offline vocabulary.
  --practice    Quiz yourself on saved terms or choose a topic or language.
  --language    Select starter examples by language (en, es, fr, de, pt, zh, ja).
  --model NAME  Use an installed local Ollama model for free-form editing or explanations.
  --memory      Append up to three matching repository lessons after editing.
  --teach       Save or update an offline vocabulary entry.
  --vocabulary  Review your saved entries.
  --forget      Remove a saved entry.

The offline editor uses your vocabulary and a starter glossary. Only --model
sends the input to local Ollama. Review the draft before sharing it."
            );
            return Ok(());
        }
        [flag, rest @ ..] if flag == "--lookup" || flag == "--practice" => {
            return study(flag, rest);
        }
        [flag, original, term, meaning] if flag == "--teach" => {
            return personal::teach(&Term {
                original: original.clone(),
                term: term.clone(),
                meaning: meaning.clone(),
            });
        }
        [flag, original] if flag == "--forget" => {
            return if personal::forget(original)? {
                Ok(())
            } else {
                Err("phrase not found in your prompt vocabulary".into())
            };
        }
        [flag] if flag == "--vocabulary" => {
            for entry in personal::load()? {
                println!("{entry}");
            }
            return Ok(());
        }
        _ => {}
    }

    let mut memory = false;
    let mut explain = false;
    let mut examples = false;
    let mut learn = false;
    let mut model = None;
    let mut output = None;
    while let [flag, rest @ ..] = args {
        match flag.as_str() {
            "--memory" if !memory => memory = true,
            "--explain" if !explain => explain = true,
            "--examples" if !examples => examples = true,
            "--learn" if !learn => learn = true,
            "--explain-to" | "--model" => {
                let Some((value, tail)) = rest.split_first() else {
                    return Err(USAGE.into());
                };
                let slot = if flag == "--model" {
                    &mut model
                } else {
                    &mut output
                };
                if slot.is_some() || value.is_empty() || value.starts_with('-') {
                    return Err(USAGE.into());
                }
                *slot = Some(value.as_str());
                args = tail;
                continue;
            }
            _ => break,
        }
        args = rest;
    }
    if output.is_some() && (memory || explain || examples || learn) {
        return Err(
            "--explain-to cannot be combined with --memory, --explain, --examples or --learn"
                .into(),
        );
    }
    if learn && (args.is_empty() || matches!(args, [dash] if dash == "-")) {
        return Err("--learn uses stdin for confirmations. Pass the text as an argument.".into());
    }
    let input = match args {
        [flag, rest @ ..] if flag == "--" => rest.join(" "),
        [] if io::stdin().is_terminal() => return Err(USAGE.into()),
        [] => read_stdin()?,
        [arg] if arg == "-" => read_stdin()?,
        [first, ..] if first.starts_with('-') => return Err(USAGE.into()),
        _ => args.join(" "),
    };
    let input = strip_terminal_controls(&input);
    let request = input.trim_end_matches('\n');
    if request.trim().is_empty() {
        return Err(USAGE.into());
    }
    if let Some(file) = output {
        return export::save(file, request, model);
    }
    let generated = model
        .map(|name| model::rewrite(name, request))
        .transpose()?;
    let Rewrite {
        prompt: mut draft,
        vocabulary,
    } = match generated {
        Some(edit) if changed_wording(request, &edit.prompt) => edit,
        edit => {
            let local = offline(request, &personal::load()?);
            edit.filter(|_| local.prompt == request).unwrap_or(local)
        }
    };

    if memory {
        let lessons = matching_lessons(request)?;
        if lessons.is_empty() {
            eprintln!("mw: no matching lessons in this repository's playbook");
        } else {
            draft.push_str("\n\nRepository context (past observations, verify before use)\n");
            for lesson in lessons {
                draft.push_str(&format!(
                    "\n- #{} {:?}",
                    lesson.id,
                    strip_terminal_controls(&lesson.text)
                ));
            }
        }
    }
    println!("{draft}");
    if explain || examples || learn {
        show_notes(&vocabulary, examples || learn, learn)?;
    }
    Ok(())
}

fn study(action: &str, args: &[String]) -> Result<(), String> {
    let personal;
    let entries = match args {
        [] if action == "--practice" => {
            personal = personal::load()?;
            if personal.is_empty() {
                return Err("no saved phrases yet. Try mw prompt --practice --language en or save a term with --learn".into());
            }
            personal.iter().collect()
        }
        [flag, code] if flag == "--language" => vocabulary::in_language(code)?,
        _ => {
            let query = match args {
                [query] if !query.starts_with('-') => query,
                [dash, query] if dash == "--" => query,
                _ => return Err(USAGE.into()),
            };
            if query.trim().is_empty() {
                return Err(USAGE.into());
            }
            personal = personal::load()?;
            vocabulary::lookup(query, &personal)
        }
    };
    if entries.is_empty() {
        return Err("no matching vocabulary. Try a shorter phrase or --language CODE".into());
    }
    if action == "--practice" {
        return practice::run(entries, io::stdin().lock(), io::stdout().lock());
    }
    for entry in entries {
        println!("{}", entry.note(true));
    }
    Ok(())
}

fn show_notes(entries: &[Term], examples: bool, mut learn: bool) -> Result<(), String> {
    if learn && entries.is_empty() {
        eprintln!("mw: no new terms to save. Use --teach to add your own phrase.");
    }
    for entry in entries {
        // Keep sentence-initial capitals out of the glossary. Always show the exact entry being saved.
        let entry = if learn {
            vocabulary::starter(entry)
                .filter(|s| s.entry.meaning == entry.meaning)
                .map_or(entry, |s| &s.entry)
        } else {
            entry
        };
        eprintln!("{}", entry.note(examples));
        if !learn {
            continue;
        }
        eprint!("Save for practice and future offline rewrites? [y/N/q] ");
        let mut answer = String::new();
        let len = io::stdin()
            .read_line(&mut answer)
            .map_err(|e| e.to_string())?;
        match answer.trim().to_ascii_lowercase().as_str() {
            "y" | "yes" => {
                if personal::learn(entry)? {
                    eprintln!("Saved.");
                } else {
                    eprintln!("Already saved. Use --teach to change it.");
                }
            }
            "q" | "quit" => learn = false,
            _ if len == 0 => learn = false,
            _ => {}
        }
    }
    Ok(())
}

impl Term {
    fn note(&self, examples: bool) -> String {
        let mut note = self.to_string();
        if examples {
            if let Some(starter) = vocabulary::starter(self) {
                note.push_str("\n  ");
                note.push_str(&starter.sentence());
            }
        }
        note
    }
}

impl std::fmt::Display for Term {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} → {}  {}", self.original, self.term, self.meaning)
    }
}

fn read_stdin() -> Result<String, String> {
    const LIMIT: u64 = 64 * 1024;
    let mut input = Vec::new();
    io::stdin()
        .take(LIMIT + 1)
        .read_to_end(&mut input)
        .map_err(|e| format!("reading prompt: {e}"))?;
    if input.len() as u64 > LIMIT {
        return Err("prompt exceeds the 64 KiB standard input limit".into());
    }
    String::from_utf8(input)
        .map_err(|_| "reading prompt: stream did not contain valid UTF-8".into())
}

fn matching_lessons(request: &str) -> Result<Vec<playbook::Lesson>, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let repo = repository::discover(&cwd.to_string_lossy())
        .ok_or("run mw prompt --memory inside a Git repository")?;
    let path = database_path()?;
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(Vec::new());
    }
    if std::env::var("MEMORYWHALE_NO_REDACT").as_deref() == Ok("1") {
        return Err("enable redaction before using mw prompt --memory".into());
    }
    let mut db = storage::open_read_only_snapshot(&path)?;
    let snapshot = db.transaction().map_err(|e| e.to_string())?;
    let book = playbook::assemble(&snapshot, &repo, playbook::Limits::default())?;
    Ok(playbook::matching_lessons(book, request, 3))
}

// Small models sometimes echo the text with only casing or punctuation changes.
fn changed_wording(request: &str, draft: &str) -> bool {
    fn words(text: &str) -> impl Iterator<Item = String> + '_ {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
    }
    words(request).ne(words(draft))
}

fn offline(request: &str, personal: &[Term]) -> Rewrite {
    let mut result = vocabulary::rewrite(request, personal);
    let draft = polish(&result.prompt);
    // An opening edit must not replace the term we just taught.
    if result
        .vocabulary
        .first()
        .is_none_or(|first| draft.to_lowercase().contains(&first.term.to_lowercase()))
    {
        result.prompt = draft;
    }
    result
}

fn polish(input: &str) -> String {
    const REQUESTS: &[(&str, &str)] = &[
        ("find out why", "investigate why"),
        ("figure out what's wrong with", "diagnose the problem with"),
        ("find out what's wrong with", "diagnose the problem with"),
        ("fix the thing where", "fix the issue where"),
        (
            "fix the bug that happens every now and then",
            "fix the intermittent bug",
        ),
        ("tell me why", "explain why"),
        ("tell me how", "explain how"),
        ("walk me through", "give a walkthrough of"),
        ("take a look at", "review"),
        ("have a look at", "review"),
        ("come up with", "suggest"),
        ("look into", "investigate"),
        ("don’t", "do not"),
        ("don't", "do not"),
        ("make sure that", "ensure that"),
        ("make it so that", "ensure that"),
        (
            "make this sound more professional",
            "rewrite this in a professional tone",
        ),
        ("make the page load faster", "reduce the page load time"),
        ("make the app load faster", "reduce the app's load time"),
        (
            "make the website look better",
            "improve the website's visual design",
        ),
        ("make the app easier to use", "improve the app's usability"),
        ("make this load faster", "reduce the loading time"),
        ("make this work on phones", "adapt this for mobile devices"),
        ("check if", "check whether"),
        ("make sure", "ensure"),
        ("get rid of", "remove"),
        (
            "make this code easier to read",
            "improve the readability of this code",
        ),
        (
            "make this code faster",
            "improve the performance of this code",
        ),
        ("write tests for", "add tests for"),
        ("help me debug", "help me diagnose"),
    ];
    const VERBS: &str = "add analyze build change check compare create debug describe document explain find fix help \
        implement improve increase investigate make optimize refactor remove respond review rewrite share show simplify summarize test update verify write";

    fn after<'a>(text: &'a str, phrase: &str) -> Option<&'a str> {
        let start = text.get(..phrase.len())?;
        let tail = &text[phrase.len()..];
        (start.eq_ignore_ascii_case(phrase)
            && (matches!(tail, "" | "?" | "." | "!") || tail.starts_with([' ', '\t'])))
        .then_some(tail)
    }

    let mut body = input;
    for group in [
        &["hey,", "hi,", "hey", "hi", "hello,", "okay", "ok"][..],
        &["please", "pls", "plz"],
        &[
            "could you",
            "can you",
            "would you",
            "would u",
            "i want you to",
            "can u",
            "could u",
            "i need you to",
        ],
        &["please", "pls", "plz"],
    ] {
        if let Some(rest) = group.iter().find_map(|word| after(body, word)) {
            body = rest.trim_start_matches([' ', '\t']);
        }
    }

    let rewrite = REQUESTS.iter().find_map(|&(phrase, replacement)| {
        let tail = after(body, phrase)?;
        if phrase.ends_with("faster") && after(tail.trim_start(), "than").is_some() {
            return None;
        }
        Some((replacement, tail))
    });
    let (action, tail) = match rewrite {
        Some(pair) => pair,
        None => {
            let Some((verb, _)) = body.split_once([' ', '\t']) else {
                return input.to_owned();
            };
            let Some(action) = VERBS
                .split_ascii_whitespace()
                .find(|word| word.eq_ignore_ascii_case(verb))
            else {
                return input.to_owned();
            };
            if body == input
                && (matches!(action, "make" | "test" | "find" | "help")
                    || body[verb.len()..].trim_start().starts_with('-'))
            {
                return input.to_owned();
            }
            (action, &body[verb.len()..])
        }
    };

    if action == "do not" && input.ends_with('?') {
        return input.to_owned();
    }
    if body != input && input.ends_with('?') {
        return format!("Could you {action}{tail}");
    }
    let mut output = format!("{action}{tail}");
    output[..1].make_ascii_uppercase();
    if !input.contains('\n')
        && input
            .split_whitespace()
            .next_back()
            .is_some_and(|word| word.chars().all(|c| c.is_ascii_alphabetic()))
    {
        output.push('.');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{changed_wording, offline, Term};

    fn polish(input: &str) -> String {
        offline(input, &[]).prompt
    }

    #[test]
    fn cosmetic_model_edits_leave_room_for_offline_vocabulary() {
        let text = "un error que aparece y desaparece";
        assert!(!changed_wording(text, "Un error que aparece y desaparece."));
        assert!(!changed_wording("请把背景弄模糊", "请把背景弄模糊。"));
        assert!(changed_wording(text, "Un error intermitente."));
        assert!(changed_wording("请把背景弄模糊", "请让背景虚化。"));
    }

    #[test]
    fn keeps_a_personal_term_in_the_final_draft() {
        let term = Term {
            original: "take a peek at".into(),
            term: "take a look at".into(),
            meaning: "Look at something briefly.".into(),
        };
        let draft = offline("take a peek at this", &[term]);
        assert_eq!(draft.prompt, "take a look at this");
        assert_eq!(draft.vocabulary[0].term, "take a look at");
    }

    #[test]
    fn distinguishes_playback_speed_from_software_performance() {
        assert_eq!(
            polish("Can you speed up the video to 1.5x?"),
            "Could you increase the playback speed of the video to 1.5x?"
        );
    }

    #[test]
    fn makes_the_request_direct_without_claiming_a_cause() {
        assert_eq!(
            polish("hey, can u pls figure out why login sometimes fails"),
            "Investigate why login sometimes fails."
        );
        assert_eq!(
            polish("could you check if the parser can handle UTF-8?"),
            "Could you check whether the parser can handle UTF-8?"
        );
    }

    #[test]
    fn keeps_questions_and_constraints_intact() {
        assert_eq!(
            polish("can you check whether this is safe?"),
            "Could you check whether this is safe?"
        );
        assert_eq!(
            polish("can you make the page load faster than 1s?"),
            "Could you make the page load faster than 1s?"
        );
        assert_eq!(
            polish("pls don't delete anything"),
            "Do not delete anything."
        );
        assert_eq!(
            polish("pls make the page load faster without changing the layout"),
            "Reduce the page load time without changing the layout."
        );
    }

    #[test]
    fn preserves_literals_and_constraints() {
        let tail = "src/main.rs without changing --force, \"pls\" or 'speed up'\n\
                    ```sh\ncan u fix https://demo.test/a?q=x\n```";
        assert_eq!(
            polish(&format!("pls take a look at {tail}")),
            format!("Review {tail}")
        );
        assert_eq!(polish("can u fix `a.b`"), "Fix `a.b`");
        assert_eq!(polish("fix foo.txt"), "Fix foo.txt");
    }

    #[test]
    fn leaves_unrecognized_or_ambiguous_requests_alone() {
        for input in [
            "can you not delete anything?",
            "maybe speed up the build",
            "Speed up the music without changing pitch.",
            "Clean up this code without refactoring it.",
            "修复此错误",
            "dont les derniers chiffres sont disponibles.",
            "fix.sh --test",
            "test -f config.toml",
            "make test",
            "make clean",
            "find . -name Dockerfile",
            "don't you think we should remove it?",
            "Can you not delete this?",
            "https://host/file",
            "hey, could you maybe update this?",
        ] {
            assert_eq!(polish(input), input);
        }
    }
}
