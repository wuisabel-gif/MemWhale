//! A generated block inside a file a person also writes in, such as
//! `AGENTS.md`. The block sits between a start marker and an end marker, and
//! only the text between the two is ever replaced.

/// `document` with `block` in place of the block between `start` and `end`,
/// or appended when there is none. What the person wrote around it is kept
/// as it is.
pub fn write_into(document: &str, block: &str, start: &str, end: &str) -> String {
    let found = document.find(start).and_then(|from| {
        let to = document[from..].find(end)? + from + end.len();
        Some((from, to))
    });
    match found {
        Some((from, to)) => {
            // The block brings its own line ending; drop the one it replaces.
            let after = &document[to..];
            let after = after
                .strip_prefix("\r\n")
                .or_else(|| after.strip_prefix('\n'))
                .unwrap_or(after);
            format!("{}{block}{after}", &document[..from])
        }
        None if document.is_empty() => block.to_string(),
        None => {
            let line_end = if document.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            // Preserve Markdown hard breaks and all existing blank lines.
            let mut written = document.to_owned();
            if !written.ends_with('\n') {
                written.push_str(line_end);
            }
            if !written.ends_with("\n\n") && !written.ends_with("\n\r\n") {
                written.push_str(line_end);
            }
            written.push_str(block);
            written
        }
    }
}

/// Whether `document` has a `start` marker with no `end` marker after it.
/// Writing into such a file would leave two start markers, and the next
/// write would replace everything between them.
pub fn unclosed(document: &str, start: &str, end: &str) -> bool {
    document
        .find(start)
        .is_some_and(|from| !document[from..].contains(end))
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "<!-- a:start";
    const END: &str = "<!-- a:end -->";

    #[test]
    fn two_generated_blocks_in_one_file_do_not_touch_each_other() {
        let a = "<!-- a:start -->\n- a\n<!-- a:end -->\n";
        let b = "<!-- b:start -->\n- b\n<!-- b:end -->\n";
        let both = write_into(
            &write_into("# Mine\n", a, START, END),
            b,
            "<!-- b:start",
            "<!-- b:end -->",
        );
        assert_eq!(both, format!("# Mine\n\n{a}\n{b}"));
        let a2 = "<!-- a:start -->\n- a, again\n<!-- a:end -->\n";
        assert_eq!(
            write_into(&both, a2, START, END),
            format!("# Mine\n\n{a2}\n{b}")
        );
    }

    #[test]
    fn a_windows_line_ending_after_the_block_is_not_doubled() {
        let block = "<!-- a:start -->\r\n- a\r\n<!-- a:end -->\r\n";
        let document = format!("# Mine\r\n\r\n{block}After.\r\n");
        assert_eq!(write_into(&document, block, START, END), document);
    }

    #[test]
    fn a_start_marker_with_no_end_is_unclosed() {
        assert!(unclosed("<!-- a:start -->\n- a\n", START, END));
        assert!(!unclosed("<!-- a:start -->\n<!-- a:end -->\n", START, END));
        assert!(!unclosed("nothing generated here\n", START, END));
        // An end marker before the start does not close it.
        assert!(unclosed("<!-- a:end -->\n<!-- a:start -->\n", START, END));
    }
}
