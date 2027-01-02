use super::{Rewrite, Term};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

pub(super) struct Starter {
    pub(super) entry: Term,
    pub(super) template: &'static str,
    language: &'static str,
    pub(super) diagram: Option<&'static str>,
}

impl Starter {
    pub(super) fn sentence(&self) -> String {
        self.template.replace("{}", &self.entry.term)
    }
}

static STARTER: LazyLock<Vec<Starter>> = LazyLock::new(|| {
    include_str!("vocabulary.tsv")
        .lines()
        .map(|line| {
            let mut fields = line.split('\t');
            Starter {
                entry: Term {
                    original: fields.next().unwrap().into(),
                    term: fields.next().unwrap().into(),
                    meaning: fields.next().unwrap().into(),
                },
                template: fields.next().unwrap(),
                language: fields.next().unwrap(),
                diagram: fields.next(),
            }
        })
        .collect()
});

fn entries(personal: &[Term]) -> impl Iterator<Item = &Term> {
    personal.iter().chain(STARTER.iter().map(|s| &s.entry))
}

pub(super) fn in_language(language: &str) -> Result<Vec<&'static Term>, String> {
    let entries: Vec<_> = STARTER
        .iter()
        .filter(|s| s.language.eq_ignore_ascii_case(language))
        .map(|s| &s.entry)
        .collect();
    if entries.is_empty() {
        return Err("choose a starter language from en, es, fr, de, pt, zh, ja".into());
    }
    Ok(entries)
}

pub(super) fn study_key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .nfc()
        .collect()
}

pub(super) fn lookup<'a>(query: &str, personal: &'a [Term]) -> Vec<&'a Term> {
    let query = study_key(query);
    let mut seen = HashSet::new();
    let mut matches = Vec::new();
    for entry in entries(personal) {
        let phrase = study_key(&entry.original);
        if !seen.insert(phrase.clone()) {
            continue;
        }
        let term = study_key(&entry.term);
        let rank = if phrase == query || term == query {
            0
        } else if phrase.contains(&query) || term.contains(&query) {
            1
        } else if study_key(&entry.meaning).contains(&query) {
            2
        } else {
            continue;
        };
        matches.push((rank, entry));
    }
    matches.sort_by_key(|&(rank, _)| rank);
    matches.into_iter().map(|(_, entry)| entry).collect()
}

pub(super) fn starter(entry: &Term) -> Option<&'static Starter> {
    let original = entry.original.to_lowercase();
    let term = entry.term.to_lowercase();
    STARTER.iter().find(|s| {
        s.entry.original.to_lowercase() == original && s.entry.term.to_lowercase() == term
    })
}

pub(super) static LITERALS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?xs)
            \x60{3} .*? (?: \x60{3} | \z )
          | ~~~ .*? (?: ~~~ | \z )
          | \x60{2} .*? (?: \x60{2} | \z )
          | \x60 [^\x60]* (?: \x60 | \z )
          | " (?: [^"\\] | \\. )* (?: " | \z )
          | \B' (?: [^'\\] | \\. | '\b )* (?: '\B | \z )
          | “ [^”]* (?: ” | \z )
          | ‘ [^’]* (?: ’ | \z )
          | « [^»]* (?: » | \z )
          | 「 [^」]* (?: 」 | \z )
          | [\w.@:~%+-]* [/\\@=] \S*
          | [\w-]+ (?: \. [\w-]+ )+
          | -- [\w-]+
        "#,
    )
    .unwrap()
});

fn boundary(c: Option<char>) -> bool {
    // A word may start mid-sentence in Chinese and Japanese without a space.
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[[\w'’-]--[\p{Han}\p{Hiragana}\p{Katakana}]]").unwrap());
    c.is_none_or(|c| !WORD.is_match(c.encode_utf8(&mut [0; 4])))
}

fn matches_phrase(text: &str, phrase: &str) -> bool {
    let Some(source) = text.get(..phrase.len()) else {
        return false;
    };
    let tail = &text[phrase.len()..];
    // A following noun changes the meaning of these clauses.
    if matches!(
        phrase,
        "dime qué te parece" | "los pasos que siguen" | "let me know what you think"
    ) && tail.trim_start().starts_with(char::is_alphanumeric)
    {
        return false;
    }
    if !boundary(tail.chars().next())
        || (phrase.ends_with(" faster")
            && tail
                .split_whitespace()
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case("than")))
    {
        return false;
    }
    if phrase.is_ascii() {
        phrase.eq_ignore_ascii_case(source)
    } else {
        phrase
            .chars()
            .flat_map(char::to_lowercase)
            .eq(source.chars().flat_map(char::to_lowercase))
    }
}

pub(super) fn rewrite(text: &str, custom: &[Term]) -> Rewrite {
    let mut phrases: HashMap<char, Vec<&Term>> = HashMap::new();
    for entry in entries(custom) {
        if let Some(key) = entry.original.chars().flat_map(char::to_lowercase).next() {
            phrases.entry(key).or_default().push(entry);
        }
    }
    for choices in phrases.values_mut() {
        // Keep a personal definition ahead of the same starter phrase.
        choices.sort_by_key(|t| std::cmp::Reverse(t.original.len()));
    }
    let mut prompt = String::with_capacity(text.len());
    let mut vocabulary = Vec::new();
    let mut seen = HashSet::new();
    let mut literals = LITERALS.find_iter(text).peekable();
    let mut pos = 0;
    while pos < text.len() {
        let end = literals.peek().map_or(text.len(), |m| m.start());
        if end == pos {
            let literal = literals.next().unwrap();
            prompt.push_str(literal.as_str());
            pos = literal.end();
            continue;
        }
        let remaining = &text[pos..end];
        let first = remaining.chars().next().unwrap();
        let key = first.to_lowercase().next().unwrap();
        let matched = phrases
            .get(&key)
            .filter(|_| boundary(text[..pos].chars().next_back()))
            .and_then(|choices| {
                choices
                    .iter()
                    .find(|t| matches_phrase(remaining, &t.original))
            });
        let Some(entry) = matched else {
            prompt.push(first);
            pos += first.len_utf8();
            continue;
        };
        let source = &remaining[..entry.original.len()];
        let mut term = entry.term.clone();
        if first.is_uppercase() {
            if let Some(initial) = term.chars().next().filter(|c| c.is_lowercase()) {
                term.replace_range(..initial.len_utf8(), &initial.to_uppercase().to_string());
            }
        }
        prompt.push_str(&term);
        if source != term && seen.insert(&entry.original) {
            vocabulary.push(Term {
                original: source.into(),
                term,
                meaning: entry.meaning.clone(),
            });
        }
        pos += source.len();
    }
    Rewrite { prompt, vocabulary }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teaches_the_terms_used_once_in_reading_order() {
        let result = rewrite(
            "A view from above, a view from above, and a background that's out of focus.",
            &[],
        );
        assert_eq!(
            result.prompt,
            "A top-down view, a top-down view, and a defocused background."
        );
        assert_eq!(result.vocabulary.len(), 2);
        assert_eq!(result.vocabulary[0].original, "A view from above");
        assert_eq!(result.vocabulary[0].term, "A top-down view");
        assert!(result.vocabulary[0].meaning.contains("above"));
        assert_eq!(result.vocabulary[1].term, "defocused background");
    }

    #[test]
    fn uses_the_longest_phrase_and_a_custom_definition_without_chaining() {
        let custom = [
            Term {
                original: "a view".into(),
                term: "a scene".into(),
                meaning: "A scene.".into(),
            },
            Term {
                original: "a view from above".into(),
                term: "a bird's-eye view".into(),
                meaning: "The scene as seen from high above.".into(),
            },
            Term {
                original: "view".into(),
                term: "perspective".into(),
                meaning: "A point of view.".into(),
            },
        ];
        let result = rewrite("Add a view from above.", &custom);
        assert_eq!(result.prompt, "Add a bird's-eye view.");
        assert_eq!(
            result.vocabulary[0].meaning,
            "The scene as seen from high above."
        );
        assert_eq!(result.vocabulary.len(), 1);
    }

    #[test]
    fn matches_phrases_inside_sentences_and_keeps_the_language() {
        let result = rewrite("¿Podemos revisar los pasos que siguen?", &[]);
        assert_eq!(result.prompt, "¿Podemos revisar los próximos pasos?");
        assert!(result.vocabulary[0]
            .meaning
            .starts_with("Los próximos pasos"));
        assert_eq!(
            rewrite("请把背景弄模糊，保留原色。", &[]).prompt,
            "请让背景虚化，保留原色。"
        );
        assert_eq!(
            rewrite("Un bug qui va et vient.", &[]).prompt,
            "Un bug intermittent."
        );
    }

    #[test]
    fn leaves_code_quotes_paths_and_other_words_intact() {
        let term = Term {
            original: "foo".into(),
            term: "bar".into(),
            meaning: "Example.".into(),
        };
        let literal = r#"'foo' "foo" “foo” «foo» `foo` foo.rs ./foo /foo C:\foo --foo
https://site.test/query?q=foo user@foo.net foobar éfoo foo_foo foó foo-bar
```rust
let foo = "foo";
```"#;
        let result = rewrite(&format!("Don't touch {literal}\nRewrite foo."), &[term]);
        assert_eq!(
            result.prompt,
            format!("Don't touch {literal}\nRewrite bar.")
        );
        assert_eq!(result.vocabulary.len(), 1);
    }

    #[test]
    fn keeps_ambiguous_clauses_and_existing_politeness() {
        for text in [
            "Dime qué te parece este proyecto.",
            "Necesito conocer los pasos que siguen los usuarios.",
            "Let me know what you think the problem is.",
        ] {
            assert_eq!(rewrite(text, &[]).prompt, text);
        }
        assert_eq!(
            rewrite("请告诉我你的想法。", &[]).prompt,
            "请分享你的看法。"
        );
    }

    #[test]
    fn starter_phrases_have_unique_keys_and_explanations() {
        let mut phrases = HashSet::new();
        for starter in STARTER.iter() {
            let entry = &starter.entry;
            assert_eq!(starter.template.matches("{}").count(), 1);
            assert!(matches!(
                starter.language,
                "en" | "es" | "fr" | "de" | "pt" | "zh" | "ja"
            ));
            assert!(phrases.insert(entry.original.to_lowercase()));
            let result = rewrite(&entry.original, &[]);
            assert_eq!(result.prompt, entry.term);
            assert_eq!(result.vocabulary.len(), 1);
            assert!(!result.vocabulary[0].meaning.trim().is_empty());
        }
    }

    #[test]
    fn avoids_changing_a_comparison() {
        let text = "Make this code run faster than the previous build";
        assert_eq!(rewrite(text, &[]).prompt, text);
    }
}
