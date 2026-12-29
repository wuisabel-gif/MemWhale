use memorywhale_cli::{database_path, playbook, repository, storage, strip_terminal_controls};
use std::io::{self, IsTerminal, Read};

const USAGE: &str = "usage: mw prompt [--memory] [--] <request... | ->";

pub(super) fn run(args: &[String]) -> Result<(), String> {
    if matches!(args, [arg] if arg == "-h" || arg == "--help") {
        println!(
            "{USAGE}\n\
            Polish a request locally. Use - for standard input or -- before literal text.\n\
            --memory  Include up to three matching lessons from this repository's playbook.\n\
            Review the output before sharing. Nothing is saved, copied or sent."
        );
        return Ok(());
    }

    let (memory, args) = match args {
        [flag, rest @ ..] if flag == "--memory" => (true, rest),
        _ => (false, args),
    };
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
    let mut draft = polish(request);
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
    Ok(())
}

fn read_stdin() -> Result<String, String> {
    let mut input = String::new();
    const LIMIT: u64 = 64 * 1024;
    io::stdin()
        .take(LIMIT + 1)
        .read_to_string(&mut input)
        .map_err(|e| format!("reading prompt: {e}"))?;
    if input.len() as u64 > LIMIT {
        return Err("prompt exceeds the 64 KiB standard input limit".into());
    }
    Ok(input)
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

// Only rewrite the opening request. Keep the rest, including code, verbatim.
fn polish(input: &str) -> String {
    const REQUESTS: &[(&str, &str)] = &[
        ("figure out why", "investigate why"),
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
        ("dont", "do not"),
        ("make sure that", "ensure that"),
        ("make it so that", "ensure that"),
        (
            "make this sound more professional",
            "rewrite this in a professional tone",
        ),
        (
            "make this code run faster",
            "improve the performance of this code",
        ),
        ("make the page load faster", "reduce the page load time"),
        ("make the app load faster", "reduce the app's load time"),
        (
            "make the website look better",
            "improve the website's visual design",
        ),
        ("make the app easier to use", "improve the app's usability"),
        ("make this load faster", "reduce the loading time"),
        ("make it faster", "improve its performance"),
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
        ("make this faster", "improve its performance"),
        ("speed up", "improve the performance of"),
        ("clean up this code", "refactor this code"),
        ("write tests for", "add tests for"),
        ("help me debug", "help me diagnose"),
    ];
    const VERBS: &str = "add analyze build change check compare create debug describe document explain find fix help \
        implement improve investigate make optimize refactor remove review rewrite show simplify summarize test update verify write";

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
    use super::polish;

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
            "修复此错误",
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
