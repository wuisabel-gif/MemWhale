//! Local search hints for records already admitted by the caller's filters.
//! Keep metadata out of memory text, embeddings, tags and returned records.
use crate::{
    sqlite::{decode_id, Source},
    Memory,
};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

/// Only explicit hints are removed. Bare project names and outcome words
/// such as "failed" can be ordinary search terms in their own right.
pub(crate) fn is_hint(word: &str) -> bool {
    let Some((name, value)) = word.trim_matches(['.', ',', '?', '!']).split_once(':') else {
        return false;
    };
    (name.eq_ignore_ascii_case("project") && !value.is_empty())
        || ((name.eq_ignore_ascii_case("exit") || name.eq_ignore_ascii_case("session"))
            && value.parse::<i64>().is_ok())
}

#[derive(Default)]
pub(crate) struct ContextIndex(HashMap<String, Vec<i64>>);

impl ContextIndex {
    pub fn build(db: &Connection, memories: &[Memory]) -> Self {
        let mut index = Self::default();
        let allowed: HashSet<_> = memories.iter().map(|m| m.id).collect();
        // Only direct metadata. In particular, don't follow bookmark links to
        // commands or sessions that may be outside the current workspace.
        for (table, source, fields) in [
            (
                "command_runs",
                Source::Command,
                &["repository_name", "exit_code"][..],
            ),
            (
                "sessions",
                Source::Session,
                &["project", "repository_name"][..],
            ),
            ("bookmarks", Source::Note, &["session_id"][..]),
        ] {
            if !memories.iter().any(|m| decode_id(m.id).0 == source) {
                continue;
            }
            // Older and desktop schemas can lack individual fields.
            for field in fields {
                let sql = format!("SELECT id, {field} FROM {table} WHERE {field} IS NOT NULL");
                let Ok(mut stmt) = db.prepare(&sql) else {
                    continue;
                };
                let Ok(rows) = stmt.query_map([], |row| {
                    let id = row.get::<_, i64>(0)?;
                    let term = match *field {
                        "exit_code" => match row.get::<_, i64>(1)? {
                            0 => "passed exit:0".to_owned(),
                            code => format!("failed exit:{code}"),
                        },
                        "session_id" => format!("session:{}", row.get::<_, i64>(1)?),
                        _ => {
                            let name = row.get::<_, String>(1)?;
                            if name.is_empty()
                                || name.len() > 128
                                || name.contains(['/', '\\'])
                                || name.chars().any(char::is_whitespace)
                            {
                                return Ok(None);
                            }
                            format!("project:{}", name.to_lowercase())
                        }
                    };
                    Ok(Some((id, term)))
                }) else {
                    continue;
                };
                for (row, term) in rows.flatten().flatten() {
                    let Some(id) = crate::sqlite::context_id(source, row) else {
                        continue;
                    };
                    if allowed.contains(&id) {
                        for word in term.split_whitespace() {
                            index.0.entry(word.to_owned()).or_default().push(id);
                        }
                    }
                }
            }
        }
        for m in memories {
            let (source, id) = decode_id(m.id);
            if source == Source::Session {
                index
                    .0
                    .entry(format!("session:{id}"))
                    .or_default()
                    .push(m.id);
            }
        }
        index
    }

    pub fn matches(&self, query: &str) -> HashSet<i64> {
        let mut ids = HashSet::new();
        for word in query.split_whitespace() {
            let key = word.trim_matches(['.', ',', '?', '!']).to_lowercase();
            if let Some(matches) = self.0.get(&key) {
                ids.extend(matches);
            }
            if !key.contains(':') {
                if let Some(matches) = self.0.get(&format!("project:{key}")) {
                    ids.extend(matches);
                }
            }
        }
        ids
    }
}
