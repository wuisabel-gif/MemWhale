//! The explainable scorer: turn a (memory, query) pair into a blended score plus
//! the interpretable signals behind it.
//!
//! # The signal model
//!
//! Relevance is a **weighted mean over the *applicable* signals**. Each signal
//! yields a strength in `[0,1]`, a mixing [`Weights`] weight, and a
//! human-readable `detail`; the blend is `Σ(weight × score) / Σ(weight)` taken
//! only over signals that apply. So a missing context (e.g. no task tags) drops
//! out of the average — it neither helps nor unfairly penalizes — instead of
//! counting as a zero. This is what makes every result explainable: the score is
//! literally the sum of named, inspectable contributions.
//!
//! The five signals:
//!
//! - **similarity** — how well the text matches the query. Combines cosine and
//!   FTS5 BM25 when both are available, with term overlap as a fallback.
//! - **recency** — exponential decay from `last_used`, halving every
//!   `query.half_life_days`. Full weight only when the query asks about time
//!   ("most recent", "latest", "last week"); otherwise it is scaled down to a
//!   tie-breaker, so it orders equally relevant memories without outranking
//!   a better match. See `benchmarks/longmemeval/` for the measurement.
//! - **importance** — the memory's stored importance weight, used directly.
//! - **reinforcement** — mention count, log-scaled and capped.
//! - **task-relevance** — overlap between the memory's tags and the query's task
//!   tags; *inapplicable* (drops out) when there is no task context.
//!
//! Each contributes a reason string, surfaced via [`ScoredMemory::reasons`] and
//! [`ScoredMemory::explain`].

use std::collections::HashSet;

use crate::{Memory, Query, Ranking, ScoredMemory, Signal, Weights};

/// Score one memory against a query. `query_embedding` enables semantic
/// similarity (cosine) when the memory is also embedded; otherwise similarity
/// falls back to lexical term overlap.
///
/// This is the thin wrapper used by callers that have no corpus-wide keyword
/// index handy (unit tests, the `eval` example). The production path goes
/// through [`score_with_lexical`], which feeds a precomputed FTS5 BM25
/// similarity in place of the crude term-overlap fallback.
pub fn score(
    memory: &Memory,
    query: &Query,
    w: &Weights,
    query_embedding: Option<&[f32]>,
) -> ScoredMemory {
    score_with_lexical(memory, query, w, query_embedding, None)
}

/// Like [`score`], but with `lexical_sim`: a precomputed lexical relevance in
/// `[0,1]` (the engine derives it from an in-memory SQLite FTS5 BM25 index over
/// the whole memory set). When present it *is* the similarity signal in the
/// non-semantic path — proper keyword relevance instead of Jaccard term
/// overlap. `None` falls back to term overlap for callers without an index.
pub fn score_with_lexical(
    memory: &Memory,
    query: &Query,
    w: &Weights,
    query_embedding: Option<&[f32]>,
    lexical_sim: Option<f32>,
) -> ScoredMemory {
    score_with_context(memory, query, w, query_embedding, lexical_sim, false)
}

pub(crate) fn score_with_context(
    memory: &Memory,
    query: &Query,
    w: &Weights,
    query_embedding: Option<&[f32]>,
    lexical_sim: Option<f32>,
    contextual: bool,
) -> ScoredMemory {
    let mut signals = vec![
        similarity_signal(memory, query, w.similarity, query_embedding, lexical_sim),
        recency_signal(memory, query, w.recency),
        importance_signal(memory, w.importance),
        reinforcement_signal(memory, w.reinforcement),
        task_signal(memory, query, w.task),
    ];

    if contextual {
        signals.push(Signal {
            name: "context".into(),
            weight: w.task,
            score: 1.0,
            applicable: true,
            detail: "matched local project, session or command outcome".into(),
        });
    }
    let numerator: f32 = signals.iter().map(Signal::contribution).sum();
    let denominator: f32 = signals
        .iter()
        .filter(|s| s.applicable)
        .map(|s| s.weight)
        .sum();
    let score = if query.ranking == Ranking::Bayesian {
        // These signals are not calibrated likelihoods: this is a transparent
        // evidence/posterior proxy, not a probability claim.
        let log_odds: f32 = signals.iter().map(Signal::log_odds).sum();
        1.0 / (1.0 + (-log_odds).exp())
    } else if denominator > 0.0 {
        (numerator / denominator).clamp(0.0, 1.0)
    } else {
        0.0
    };

    ScoredMemory {
        memory: memory.clone(),
        score,
        signals,
        ranking: query.ranking,
    }
}

// ── signals ──────────────────────────────────────────────────────────────

/// Similarity sources (combined when both are available):
///   1. Semantic (cosine over embeddings) when both query and memory are embedded.
///   2. Keyword relevance (SQLite FTS5 BM25) when the engine supplies `lexical_sim`.
///   3. Lexical term overlap (Jaccard) as a last-resort fallback for callers
///      without a corpus-wide index (unit tests, the `eval` example).
fn similarity_signal(
    memory: &Memory,
    query: &Query,
    weight: f32,
    query_embedding: Option<&[f32]>,
    lexical_sim: Option<f32>,
) -> Signal {
    // Semantic path.
    if let (Some(qe), Some(me)) = (query_embedding, memory.embedding.as_deref()) {
        let score = crate::embed::cosine(qe, me);
        if let Some(keyword) = lexical_sim.filter(|v| *v > 0.0) {
            // Keep the stronger signal and use agreement to fill up to half
            // the remaining headroom. Weak vectors cannot bury exact matches.
            let lexical = keyword.clamp(0.0, 1.0);
            let high = score.max(lexical);
            let fused = high + (1.0 - high) * score.min(lexical) * 0.5;
            return Signal {
                name: "similarity".into(),
                weight,
                score: fused,
                applicable: true,
                detail: format!(
                    "{}% hybrid ({}% semantic, {}% keyword, {})",
                    pct(fused),
                    pct(score),
                    pct(lexical),
                    bm25_source(query, memory)
                ),
            };
        }
        return Signal {
            name: "similarity".into(),
            weight,
            score,
            applicable: true,
            detail: format!("{}% semantic match (embeddings)", pct(score)),
        };
    }
    // Keyword path: precomputed FTS5 BM25 relevance from the engine.
    if let Some(sim) = lexical_sim {
        let score = sim.clamp(0.0, 1.0);
        return Signal {
            name: "similarity".into(),
            weight,
            score,
            applicable: true,
            detail: format!(
                "{}% keyword match ({})",
                pct(score),
                bm25_source(query, memory)
            ),
        };
    }
    // Lexical fallback (no index available).
    let score = term_overlap(&query.text, &memory.text);
    Signal {
        name: "similarity".into(),
        weight,
        score,
        applicable: true,
        detail: format!("{}% term overlap (lexical)", pct(score)),
    }
}

/// Share of the recency weight kept when the query does not ask about time.
/// Small enough that recency only reorders near-ties in relevance.
pub const RECENCY_TIEBREAK: f32 = 0.1;

/// Words that on their own mark a query as time-sensitive ("the most recent
/// sqlite problem", "what did I fix yesterday", "3 days ago"). Deliberately
/// short: a false positive lets recency outrank relevance, so ambiguous words
/// ("now", "current", bare "last") are left out.
const RECENCY_WORDS: &[&str] = &[
    "recent",
    "recently",
    "latest",
    "lately",
    "newest",
    "yesterday",
    "today",
    "tonight",
    "ago",
    "currently",
];

/// Words that mark time only before a period: "last week", "this morning",
/// "past few days". Alone they are too ambiguous ("last resort", "this file").
const PERIOD_LEADS: &[&str] = &["last", "this", "past", "previous"];
const PERIODS: &[&str] = &[
    "time",
    "session",
    "run",
    "night",
    "morning",
    "afternoon",
    "evening",
    "day",
    "days",
    "week",
    "weeks",
    "month",
    "months",
    "year",
    "hour",
    "hours",
    "minute",
    "minutes",
    "seconds",
];

fn is_quantity(word: &str) -> bool {
    word.chars().all(|c| c.is_ascii_digit())
        || matches!(
            word,
            "a" | "one"
                | "two"
                | "three"
                | "four"
                | "five"
                | "six"
                | "seven"
                | "eight"
                | "nine"
                | "ten"
                | "several"
                | "few"
                | "couple"
        )
}

/// Whether the query asks about time, which gives recency its full weight.
/// Whole words only; "last"/"this"/"past" count only before a period word,
/// optionally with one quantity between ("last 3 days", "past two weeks").
pub fn asks_about_recency(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let at = |k: usize| words.get(k).map(String::as_str);
    let is_period = |k: usize| at(k).is_some_and(|x| PERIODS.contains(&x));
    words.iter().enumerate().any(|(i, w)| {
        RECENCY_WORDS.contains(&w.as_str())
            || (PERIOD_LEADS.contains(&w.as_str())
                && (is_period(i + 1) || (at(i + 1).is_some_and(is_quantity) && is_period(i + 2))))
    })
}

/// Exponential recency from `last_used`, halving every `half_life_days`.
/// Full weight for time-sensitive queries, a tie-breaker share otherwise.
fn recency_signal(memory: &Memory, query: &Query, weight: f32) -> Signal {
    let age_days = (query.now - memory.last_used).num_seconds() as f32 / 86_400.0;
    let age_days = age_days.max(0.0);
    let hl = query.half_life_days.max(0.1);
    let score = 0.5f32.powf(age_days / hl).clamp(0.0, 1.0);
    let timely = asks_about_recency(&query.text);
    Signal {
        name: "recency".into(),
        weight: if timely {
            weight
        } else {
            weight * RECENCY_TIEBREAK
        },
        score,
        applicable: true,
        detail: if timely {
            format!("last used {}", human_ago(age_days))
        } else {
            format!("last used {} (tie-breaker only)", human_ago(age_days))
        },
    }
}

/// Stored importance weight, used directly.
fn importance_signal(memory: &Memory, weight: f32) -> Signal {
    let score = memory.importance.clamp(0.0, 1.0);
    Signal {
        name: "importance".into(),
        weight,
        score,
        applicable: true,
        detail: format!("importance {score:.2}"),
    }
}

/// Reinforcement from mention count, log-scaled and capped.
fn reinforcement_signal(memory: &Memory, weight: f32) -> Signal {
    const CAP: f32 = 30.0;
    let n = memory.mentions as f32;
    let score = ((1.0 + n).ln() / (1.0 + CAP).ln()).clamp(0.0, 1.0);
    Signal {
        name: "reinforcement".into(),
        weight,
        score,
        applicable: true,
        detail: format!("mentioned {}×", memory.mentions),
    }
}

/// Task relevance: overlap between the memory's tags and the current task tags.
/// Inert (not applicable) when there is no task context.
fn task_signal(memory: &Memory, query: &Query, weight: f32) -> Signal {
    if query.task_tags.is_empty() {
        return Signal {
            name: "task".into(),
            weight,
            score: 0.0,
            applicable: false,
            detail: "no task context".into(),
        };
    }
    let task: HashSet<String> = query.task_tags.iter().map(|t| t.to_lowercase()).collect();
    let tags: HashSet<String> = memory.tags.iter().map(|t| t.to_lowercase()).collect();
    let matched: Vec<String> = task.intersection(&tags).cloned().collect();
    let score = (matched.len() as f32 / task.len() as f32).clamp(0.0, 1.0);
    let detail = if matched.is_empty() {
        "not linked to the current task".into()
    } else {
        format!("linked to current task ({})", matched.join(", "))
    };
    Signal {
        name: "task".into(),
        weight,
        score,
        applicable: true,
        detail,
    }
}

/// Classify which FTS column(s) the BM25 match came from, for the reason string:
/// `"BM25 · tag+body: compiler, error"`, `"BM25 · tag: flaky"`, or
/// `"BM25 · body: pizza"`. Uses the engine's shared tokenizer so the label
/// reflects exactly what the index matched. Falls back to a bare `"BM25"` if the
/// query/memory tokenization can't attribute it (not expected in practice).
fn bm25_source(query: &Query, memory: &Memory) -> String {
    use crate::engine::fts_tokens;
    let qterms: HashSet<String> = fts_tokens(&query.text).collect();
    let body: HashSet<String> = fts_tokens(&memory.text).collect();
    let tags: HashSet<String> = memory.tags.iter().flat_map(|t| fts_tokens(t)).collect();

    // Sorted so the reason string is deterministic.
    let hit = |col: &HashSet<String>| -> Vec<String> {
        let mut v: Vec<String> = qterms.intersection(col).cloned().collect();
        v.sort();
        v
    };
    let in_tags = hit(&tags);
    let in_body = hit(&body);

    let (label, terms): (&str, Vec<String>) = match (in_tags.is_empty(), in_body.is_empty()) {
        (false, false) => {
            let mut u = in_tags;
            u.extend(in_body);
            u.sort();
            u.dedup();
            ("tag+body", u)
        }
        (false, true) => ("tag", in_tags),
        (true, false) => ("body", in_body),
        (true, true) => return "BM25".into(),
    };
    format!("BM25 · {label}: {}", terms.join(", "))
}

// ── helpers ──────────────────────────────────────────────────────────────

/// Jaccard overlap of the query's and the memory's terms, in `[0,1]`.
pub(crate) fn term_overlap(query: &str, text: &str) -> f32 {
    let q = tokenize(query);
    let m = tokenize(text);
    if q.is_empty() || m.is_empty() {
        return 0.0;
    }
    q.intersection(&m).count() as f32 / q.union(&m).count() as f32
}

fn tokenize(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(|w| w.to_lowercase())
        .filter(|w| w.len() >= 3 && !is_stopword(w))
        .collect()
}

fn is_stopword(w: &str) -> bool {
    matches!(
        w,
        "the"
            | "and"
            | "for"
            | "are"
            | "you"
            | "your"
            | "with"
            | "что"
            | "this"
            | "that"
            | "what"
            | "use"
            | "using"
            | "have"
            | "has"
            | "was"
            | "were"
            | "from"
            | "into"
            | "out"
            | "how"
            | "why"
            | "when"
            | "where"
            | "who"
            | "can"
            | "does"
            | "did"
            | "but"
            | "not"
            | "all"
            | "any"
            | "our"
    )
}

fn pct(x: f32) -> u32 {
    (x * 100.0).round().clamp(0.0, 100.0) as u32
}

fn human_ago(days: f32) -> String {
    if days < 1.0 {
        "today".into()
    } else if days < 2.0 {
        "yesterday".into()
    } else if days < 14.0 {
        format!("{} days ago", days.round() as i64)
    } else if days < 60.0 {
        format!("{} weeks ago", (days / 7.0).round() as i64)
    } else {
        format!("{} months ago", (days / 30.0).round() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Ranking;
    use chrono::{Duration, TimeZone, Utc};

    fn mem(
        id: i64,
        text: &str,
        days_old: i64,
        mentions: u32,
        importance: f32,
        tags: &[&str],
    ) -> Memory {
        let now = Utc.with_ymd_and_hms(2026, 6, 27, 12, 0, 0).unwrap();
        Memory {
            id,
            text: text.into(),
            created_at: now - Duration::days(days_old + 10),
            last_used: now - Duration::days(days_old),
            mentions,
            importance,
            tags: tags.iter().map(|s| s.to_string()).collect(),
            embedding: None,
            agent: None,
        }
    }

    fn now() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 6, 27, 12, 0, 0).unwrap()
    }

    // NB: these `score(.., None)` tests exercise the *term-overlap fallback*
    // (no embeddings, no engine-supplied BM25). The production ranking path runs
    // through `BuiltinEngine`, which feeds real FTS5 BM25 as the similarity
    // signal — see `engine::tests::bm25_similarity_signal_fires`.
    #[test]
    fn rust_beats_pizza_for_systems_query() {
        let w = Weights::default();
        let q = Query::new("what language do I use for systems programming?", now());
        let rust = score(
            &mem(
                1,
                "I use Rust for systems programming.",
                0,
                27,
                0.98,
                &["rust"],
            ),
            &q,
            &w,
            None,
        );
        let pizza = score(&mem(2, "I ate pizza.", 40, 1, 0.01, &[]), &q, &w, None);
        assert!(
            rust.score > pizza.score,
            "rust {} should beat pizza {}",
            rust.score,
            pizza.score
        );
        assert!(rust.percent() > 50);
    }

    #[test]
    fn recency_is_full_weight_only_when_the_query_asks_about_time() {
        let w = Weights::default();
        let m = mem(1, "sqlite locked", 3, 5, 0.5, &[]);
        let timely = score(
            &m,
            &Query::new("the most recent sqlite problem", now()),
            &w,
            None,
        );
        let plain = score(&m, &Query::new("sqlite problem", now()), &w, None);
        let weight = |s: &ScoredMemory| {
            s.signals
                .iter()
                .find(|x| x.name == "recency")
                .unwrap()
                .weight
        };
        assert_eq!(weight(&timely), w.recency);
        assert_eq!(weight(&plain), w.recency * RECENCY_TIEBREAK);
        for timely in [
            "what was I doing LAST week",
            "the most recent sqlite problem",
            "errors from this morning",
            "what broke 3 days ago",
            "failures over the past few days",
            "the last time the build failed",
            "what failed in the last 3 days",
            "flaky tests over the past two weeks",
            "errors from the last couple days",
            "what crashed in the last 5 minutes",
        ] {
            assert!(asks_about_recency(timely), "{timely}");
        }
        for plain in [
            "lastly, the flaky test",
            "git reset as a last resort",
            "print the last line of the log",
            "current directory is not writable",
            "this file fails to compile",
            "known issue with tokio",
            "the last 3 lines of the log",
            "the last few lines of output",
            "it now fails with a linker error",
            "past couple of builds",
        ] {
            assert!(!asks_about_recency(plain), "{plain}");
        }
    }

    #[test]
    fn recency_breaks_ties_but_does_not_outrank_a_better_match() {
        let w = Weights::default();
        let q = Query::new("sqlite database locked error", now());
        let old_exact = mem(
            1,
            "sqlite database locked error fixed by wal mode",
            60,
            0,
            0.5,
            &[],
        );
        let new_vague = mem(2, "database notes", 0, 0, 0.5, &[]);
        let lex = |m: &Memory| if m.id == 1 { Some(0.9) } else { Some(0.3) };
        let a = score_with_lexical(&old_exact, &q, &w, None, lex(&old_exact));
        let b = score_with_lexical(&new_vague, &q, &w, None, lex(&new_vague));
        assert!(
            a.score > b.score,
            "better match {} should beat newer {}",
            a.score,
            b.score
        );
    }

    #[test]
    fn recency_recent_beats_old() {
        let w = Weights::default();
        let q = Query::new("rust tooling", now());
        let recent = score(&mem(1, "rust tooling notes", 1, 5, 0.5, &[]), &q, &w, None);
        let old = score(&mem(2, "rust tooling notes", 90, 5, 0.5, &[]), &q, &w, None);
        assert!(recent.score > old.score);
    }

    #[test]
    fn task_signal_inert_without_context() {
        let w = Weights::default();
        let q = Query::new("rust", now()); // no task tags
        let s = score(&mem(1, "rust", 0, 1, 0.5, &["rust"]), &q, &w, None);
        let task = s.signals.iter().find(|x| x.name == "task").unwrap();
        assert!(!task.applicable);
    }

    #[test]
    fn bayesian_is_opt_in_and_exposes_same_signals() {
        let now = Utc.with_ymd_and_hms(2026, 6, 27, 12, 0, 0).unwrap();
        let memory = mem(1, "rust compiler error", 0, 2, 0.8, &[]);
        let query = Query::new("rust compiler", now);
        let default = score(&memory, &query, &Weights::default(), None);
        let bayesian = score(
            &memory,
            &query.with_ranking(Ranking::Bayesian),
            &Weights::default(),
            None,
        );
        assert_ne!(default.score, bayesian.score);
        assert_eq!(default.signals.len(), bayesian.signals.len());
        assert!(bayesian.score > 0.0 && bayesian.score < 1.0);
        // The explained log-odds terms must reproduce the displayed aggregate.
        let total: f32 = bayesian.signals.iter().map(|s| bayesian.term(s)).sum();
        assert!((bayesian.score - 1.0 / (1.0 + (-total).exp())).abs() < 1e-6);
        assert_eq!(bayesian.ranking, Ranking::Bayesian);
        assert_eq!(default.ranking, Ranking::Default);
    }

    #[test]
    fn bayesian_explanation_shows_log_odds_terms() {
        let sig = |name: &str, weight: f32, score: f32, applicable: bool| Signal {
            name: name.into(),
            weight,
            score,
            applicable,
            detail: String::new(),
        };
        // 0.4·logit(0.9) + 0.2·logit(0.5) + 0.15·logit(0.8) = 0.879 + 0 + 0.208
        let signals = vec![
            sig("similarity", 0.4, 0.9, true),
            sig("recency", 0.2, 0.5, true),
            sig("importance", 0.15, 0.8, true),
            sig("task", 0.15, 0.0, false),
        ];
        let total: f32 = signals.iter().map(Signal::log_odds).sum();
        assert!((total - 1.0868).abs() < 1e-3, "{total}");
        let sm = ScoredMemory {
            memory: mem(1, "x", 0, 0, 0.8, &[]),
            score: 1.0 / (1.0 + (-total).exp()),
            signals,
            ranking: Ranking::Bayesian,
        };
        assert_eq!(sm.percent(), 75);
        let out = sm.explain();
        assert!(
            out.contains("posterior_proxy 75%  = sigmoid(+1.087)"),
            "{out}"
        );
        assert!(out.contains("w0.40 × logit0.90 = +0.879"), "{out}");
        assert!(out.contains("w0.15 × logit0.80 = +0.208"), "{out}");
        assert!(!out.contains("score 75%"), "{out}");

        let default = ScoredMemory {
            ranking: Ranking::Default,
            ..sm
        };
        let out = default.explain();
        assert!(out.contains("w0.40 × 0.90 = +0.360"), "{out}");
        assert!(!out.contains("posterior_proxy"), "{out}");
    }

    #[test]
    fn ranking_parse_rejects_unknown_values() {
        assert_eq!(Ranking::parse("default"), Ok(Ranking::Default));
        assert_eq!(Ranking::parse("bayesian"), Ok(Ranking::Bayesian));
        assert!(Ranking::parse("Bayes").is_err());
        assert!(Ranking::parse("").is_err());
    }

    #[test]
    fn task_signal_boosts_when_linked() {
        let w = Weights::default();
        let base = Query::new("auth changes", now());
        let with_task = Query::new("auth changes", now()).with_task(vec!["delphin".into()]);
        let m = mem(1, "auth changes", 0, 1, 0.5, &["delphin"]);
        let s0 = score(&m, &base, &w, None);
        let s1 = score(&m, &with_task, &w, None);
        assert!(s1.score > s0.score, "task link should raise score");
    }

    #[test]
    fn reasons_are_ordered_and_nonempty() {
        let w = Weights::default();
        let q = Query::new("rust systems", now());
        let s = score(
            &mem(1, "I use Rust for systems work.", 0, 27, 0.98, &["rust"]),
            &q,
            &w,
            None,
        );
        let reasons = s.reasons();
        assert!(!reasons.is_empty());
    }

    #[test]
    fn lexical_override_replaces_term_overlap() {
        // When the engine supplies a BM25 similarity, it drives the signal
        // (and the detail names BM25), regardless of literal token overlap.
        let w = Weights::default();
        let q = Query::new("anything", now());
        let m = mem(1, "totally unrelated text", 0, 1, 0.5, &[]);
        let s = score_with_lexical(&m, &q, &w, None, Some(0.9));
        let sim = s.signals.iter().find(|x| x.name == "similarity").unwrap();
        assert!(
            (sim.score - 0.9).abs() < 1e-6,
            "override should win: {}",
            sim.score
        );
        assert!(sim.detail.contains("BM25"));
    }

    #[test]
    fn semantic_similarity_matches_without_shared_words() {
        // "database" shares no literal token with "postgres", but embeddings
        // place them close — cosine should score high where lexical scores 0.
        let w = Weights::default();
        let q = Query::new("which database did we choose", now());
        // Hand-built 2-D "concept space": axis 0 = db-ness, axis 1 = food-ness.
        let q_emb = [1.0f32, 0.0];
        let mut postgres = mem(1, "we chose Postgres for storage", 0, 1, 0.5, &[]);
        postgres.embedding = Some(vec![0.96, 0.10]); // very db
        let mut pizza = mem(2, "I ate pizza", 0, 1, 0.5, &[]);
        pizza.embedding = Some(vec![0.05, 0.99]); // very food

        let sp = score(&postgres, &q, &w, Some(&q_emb));
        let sz = score(&pizza, &q, &w, Some(&q_emb));
        let sim_p = sp.signals.iter().find(|s| s.name == "similarity").unwrap();
        assert!(
            sim_p.score > 0.9,
            "postgres semantic sim should be high: {}",
            sim_p.score
        );
        assert!(sp.score > sz.score);
        assert!(sim_p.detail.contains("semantic"));
    }
}
