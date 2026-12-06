//! What a finding is known by from one run to the next.

use std::collections::HashMap;
use std::fmt::Write as _;

use sha2::{Digest, Sha256};

use crate::report::{Checked, Report};

/// What the parts of a fingerprint begin with, so that no other digest of
/// the same parts is taken for one.
const TAG: &str = "lunarlight-doctor/fingerprint/1";

/// The fingerprint of each check of `report`, in the order of its checks.
///
/// A service that keeps findings across runs, such as code scanning or a
/// merge request's code quality, tells a finding it has seen from a new
/// one by its fingerprint. So the fingerprint is made of what the finding
/// is: the doctor's name, the check's id, the file it points at and what
/// it found (`what`). The line is left out, because a line added above a
/// setting moves it and does not make its finding another. With `what` in
/// it, a check that answers once for each of several things, such as each
/// unknown key of a file, gives each its own fingerprint, and repairing
/// one leaves the others' alone; a finding whose `what` quotes a value
/// that changes is a new finding each time the value does.
///
/// Two checks of a report may still say the same thing with the same id
/// about the same file, so the last part is how many checks before it in
/// the report did that: the first is `0`. Each fingerprint of a report is
/// therefore its own, which a service that drops all but one of a
/// fingerprint needs.
///
/// The parts are written as netstrings (`<length>:<bytes>,`, the length
/// in bytes of UTF-8, in decimal), so no two lists of parts are written
/// the same way, and the fingerprint is the SHA-256 of what they make, as
/// 64 lower-case hex digits. A finding that points at no file has the
/// empty file.
pub(crate) fn fingerprints(report: &Report) -> Vec<String> {
    let mut seen: HashMap<(&str, &str, &str), usize> = HashMap::new();
    report
        .checks()
        .iter()
        .map(|checked| {
            let file = file(checked);
            let what = checked.finding().what();
            let before = seen.entry((checked.id(), file, what)).or_insert(0);
            let occurrence = *before;
            *before = occurrence.saturating_add(1);
            digest(&[
                TAG,
                report.name(),
                checked.id(),
                file,
                what,
                &occurrence.to_string(),
            ])
        })
        .collect()
}

/// The file `checked` points at, or the empty file.
fn file(checked: &Checked) -> &str {
    checked
        .finding()
        .location()
        .map_or("", crate::location::Location::file)
}

/// The SHA-256 of `parts` written as netstrings, in lower-case hex.
fn digest(parts: &[&str]) -> String {
    let mut written = String::new();
    for part in parts {
        // Writing to a `String` cannot fail, so there is no error to hand on.
        let _ = write!(written, "{}:{part},", part.len());
    }
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(written.as_bytes()) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Finding;
    use crate::location::Location;

    #[test]
    fn the_parts_are_netstrings_under_the_tag() {
        // printf '31:lunarlight-doctor/fingerprint/1,6:doctor,1:a,0:,4:fine,1:0,' | shasum -a 256
        let mut report = Report::new("doctor");
        report.push("a", "A", Finding::ok("fine"));
        assert_eq!(
            fingerprints(&report),
            [digest(&[TAG, "doctor", "a", "", "fine", "0"])]
        );
        assert_eq!(
            digest(&[TAG, "doctor", "a", "", "fine", "0"]),
            "a719384987db054d7d47384ad0be46af75965c1437f72fc114a07481f5d2c3ed"
        );
    }

    #[test]
    fn no_two_lists_of_parts_are_written_alike() {
        assert_ne!(digest(&["ab", "c"]), digest(&["a", "bc"]));
        assert_ne!(digest(&["a:", ""]), digest(&["a", ":"]));
        assert_eq!(digest(&["é"]), digest(&["é"]));
        assert_eq!(digest(&[]).len(), 64);
    }

    #[test]
    fn a_fingerprint_is_kept_while_the_line_and_the_other_sentences_change() {
        let at = |line, what: &str, means: &str| {
            let mut report = Report::new("doctor");
            report.push(
                "disk",
                "Disk",
                Finding::warn(what, means, "todo").at(Location::at_line("app.toml", line)),
            );
            fingerprints(&report)
        };
        assert_eq!(at(3, "full", "one"), at(9, "full", "other"));
        assert_ne!(at(3, "81% full", "one"), at(3, "82% full", "one"));
    }

    #[test]
    fn the_doctor_the_check_the_file_and_what_was_found_each_tell_a_finding_apart() {
        let one = |name: &str, id: &str, file: Option<&str>, what: &str| {
            let mut report = Report::new(name);
            let finding = Finding::ok(what);
            report.push(
                id,
                "title",
                match file {
                    Some(file) => finding.at(Location::in_file(file)),
                    None => finding,
                },
            );
            fingerprints(&report).remove(0)
        };
        let first = one("doctor", "a", Some("app.toml"), "fine");
        assert_ne!(first, one("other doctor", "a", Some("app.toml"), "fine"));
        assert_ne!(first, one("doctor", "b", Some("app.toml"), "fine"));
        assert_ne!(first, one("doctor", "a", Some("b.toml"), "fine"));
        assert_ne!(first, one("doctor", "a", None, "fine"));
        assert_ne!(first, one("doctor", "a", Some("app.toml"), "other"));
        assert_eq!(
            one("doctor", "a", None, "fine"),
            one("doctor", "a", Some(""), "fine")
        );
        assert_eq!(first, one("doctor", "a", Some("app.toml"), "fine"));
    }

    #[test]
    fn a_check_that_says_the_same_again_about_one_file_is_counted() {
        let mut report = Report::new("doctor");
        let key =
            |line| Finding::fail("what", "means", "todo").at(Location::at_line("app.toml", line));
        report.push("key", "Key", key(1));
        report.push("key", "Key", Finding::ok("what"));
        report.push("key", "Key", key(2));
        report.push(
            "key",
            "Key",
            Finding::fail("else", "means", "todo").at(Location::at_line("app.toml", 3)),
        );
        report.push("other", "Other", key(3));
        let printed = fingerprints(&report);
        let parts =
            |id, file, what, occurrence| digest(&[TAG, "doctor", id, file, what, occurrence]);
        assert_eq!(printed[0], parts("key", "app.toml", "what", "0"));
        assert_eq!(printed[1], parts("key", "", "what", "0"));
        assert_eq!(printed[2], parts("key", "app.toml", "what", "1"));
        assert_eq!(printed[3], parts("key", "app.toml", "else", "0"));
        assert_eq!(printed[4], parts("other", "app.toml", "what", "0"));
        assert!(printed.iter().all(|one| one.len() == 64));
        assert!(printed.iter().all(|one| {
            one.chars()
                .all(|digit| matches!(digit, '0'..='9' | 'a'..='f'))
        }));
    }
}
