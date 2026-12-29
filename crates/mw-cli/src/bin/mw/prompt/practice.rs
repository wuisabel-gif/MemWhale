use super::{
    vocabulary::{self, study_key},
    Term,
};
use std::collections::HashSet;
use std::io::{self, BufRead, Write};

pub(super) fn run(
    mut cards: Vec<&Term>,
    input: impl BufRead,
    output: impl Write,
) -> Result<(), String> {
    let mut seen = HashSet::new();
    cards.retain(|card| seen.insert(study_key(&card.term)));
    for i in 0..cards.len().min(5) {
        let offset = getrandom::u64().map_err(|e| e.to_string())? as usize % (cards.len() - i);
        cards.swap(i, i + offset);
    }
    cards.truncate(5);
    quiz(cards, input, output).map_err(|e| format!("reading or writing practice session: {e}"))
}

fn matches_answer(answer: &str, term: &str) -> bool {
    let answer = study_key(answer);
    let term = study_key(term);
    answer == term
        || matches!(term.split_once(' '), Some(("a" | "an" | "the", rest)) if answer == rest)
}

fn quiz(mut cards: Vec<&Term>, input: impl BufRead, mut out: impl Write) -> io::Result<()> {
    writeln!(
        out,
        "Type the professional wording. Enter reveals the answer. Type :q to stop."
    )?;
    let mut lines = input.lines();
    let mut scores = Vec::new();
    for (stage, label) in [("Question", "First try"), ("Try again", "Retry")] {
        if cards.is_empty() {
            break;
        }
        let mut missed = Vec::new();
        let mut attempted = 0;
        for card in &cards {
            writeln!(
                out,
                "\n{stage} {} of {}  {}",
                attempted + 1,
                cards.len(),
                card.original
            )?;
            let example = vocabulary::starter(card);
            if let Some(starter) = example {
                writeln!(out, "{}", starter.template.replace("{}", "____"))?;
            }
            write!(out, "> ")?;
            out.flush()?;
            let Some(answer) = lines.next().transpose()? else {
                break;
            };
            if answer.trim() == ":q" {
                break;
            }
            attempted += 1;
            if matches_answer(&answer, &card.term) {
                writeln!(out, "Correct! {}", card.term)?;
            } else {
                missed.push(*card);
                writeln!(out, "Answer  {}", card.term)?;
            }
            writeln!(out, "{}", card.meaning)?;
            if let Some(starter) = example {
                writeln!(out, "{}", starter.sentence())?;
            }
        }
        if attempted > 0 {
            scores.push(format!("{label} {}/{attempted}", attempted - missed.len()));
        }
        if attempted < cards.len() {
            break;
        }
        cards = missed;
    }
    writeln!(out)?;
    if scores.is_empty() {
        writeln!(out, "No answers yet.")
    } else {
        writeln!(out, "{}", scores.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(cards: Vec<&Term>, answers: &str) -> String {
        let mut output = Vec::new();
        run(cards, answers.as_bytes(), &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn reveals_the_answer_and_retries_each_miss_once() {
        let card = vocabulary::lookup("a wireframe", &[])[0];
        let text = session(vec![card], "\n  WIREFRAME  \n");
        assert!(text.contains("____"));
        assert!(text.contains("Answer  a wireframe"));
        assert!(text.contains(&card.meaning));
        assert!(text.ends_with("First try 0/1\nRetry 1/1\n"));
        let text = session(vec![card], "sketch\nlayout\nwireframe\n");
        assert!(text.ends_with("First try 0/1\nRetry 0/1\n"));
    }

    #[test]
    fn scores_only_completed_answers_and_preserves_accents() {
        let term = vocabulary::lookup("los próximos pasos", &[])[0];
        for quit in ["", ":q\n"] {
            let text = session(vec![term], quit);
            assert!(text.ends_with("No answers yet.\n"));
            assert!(!text.contains(&term.meaning));
        }
        let text = session(vec![term], "los proximos pasos\n:q\n");
        assert!(text.ends_with("First try 0/1\n"));
        let text = session(vec![term], "LOS  PRÓXIMOS\tPASOS\n");
        assert!(text.ends_with("First try 1/1\n"));
    }

    #[test]
    fn limits_the_session_to_five_distinct_terms() {
        let term = vocabulary::lookup("a wireframe", &[])[0];
        let text = session(vec![term, term], "wireframe\nwireframe\n");
        assert!(text.ends_with("First try 1/1\n"));
        let cards = vocabulary::in_language("en").unwrap();
        let text = session(cards, &"\n".repeat(12));
        assert!(text.ends_with("First try 0/5\nRetry 0/5\n"));
    }
}
