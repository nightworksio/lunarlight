//! Whose a definition is: the first line of a file this crate writes.

use lunarlight_config::Marker;

use crate::daemon::Name;
use crate::error::Error;

/// The mark of a unit of `owner`'s, in a comment of a unit.
pub(crate) fn unit(owner: &Name) -> Result<Marker, Error> {
    marker(&format!("# Written by {owner}; sha256 "))
}

/// The mark of a property list of `owner`'s, in a comment of XML that ends
/// on the line after it.
pub(crate) fn list(owner: &Name) -> Result<Marker, Error> {
    marker(&format!("<!-- Written by {owner}; sha256 "))
}

fn marker(prefix: &str) -> Result<Marker, Error> {
    Marker::new(prefix).map_err(|_| Error::Name)
}

/// Whether `text` holds one of `lines` as a line of its own, what stands
/// before and after either apart. A line of nothing is in every text, so it
/// is in none here.
pub(crate) fn holds(text: &str, lines: &[&str]) -> bool {
    text.lines().map(str::trim).any(|line| {
        let named = |named: &&str| !line.is_empty() && named.trim() == line;
        lines.iter().any(named)
    })
}

/// Whether `text` says on its first line that this crate wrote it for
/// somebody, whoever they are.
pub(crate) fn is_marked(text: &str) -> bool {
    let first = text.lines().next().unwrap_or_default();
    let said = first
        .strip_prefix("# ")
        .or_else(|| first.strip_prefix("<!-- "));
    said.is_some_and(|said| said.starts_with("Written by ") && said.contains("; sha256 "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_held_whole_and_a_line_of_nothing_is_in_no_text() {
        let text = "[Unit]\r\n\n\tDescription=Acme \nAfter=x";
        for (line, held) in [
            ("Description=Acme", true),
            (" After=x ", true),
            ("Description", false),
            ("", false),
            (" ", false),
        ] {
            assert_eq!(holds(text, &[line]), held, "{line:?}");
            assert_eq!(holds(text, &["other", line]), held, "{line:?}");
        }
        assert!(!holds(text, &[]));
    }

    #[test]
    fn a_mark_is_known_whoever_s_it_is() {
        let owner = Name::new("other").unwrap();
        let marked = [unit(&owner), list(&owner)].map(|marker| marker.unwrap().mark("text"));
        assert!(marked.iter().all(|text| is_marked(text)));
        for text in [
            "",
            "[Unit]",
            "# Written by hand",
            "# acme; sha256 1",
            "text\n# Written by acme; sha256 1",
            "Written by acme; sha256 1",
        ] {
            assert!(!is_marked(text), "{text}");
        }
    }
}
