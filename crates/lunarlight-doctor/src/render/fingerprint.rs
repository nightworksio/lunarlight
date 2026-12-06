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
/// one by its fingerprint. So the fingerprint is what stays the same while
/// the finding does: the doctor's name, the check's id and the file it
/// points at. The line is left out, because a line added above a setting
/// moves it and does not make its finding another; and the sentences are
/// left out, because a finding that quotes a value that changes every run
/// is still the one finding.
///
/// A check may answer more than once with the same id about the same
/// file, so the last part is how many checks before it in the report did
/// that: the first is `0`. Each fingerprint of a report is therefore its
/// own, which a service that drops all but one of a fingerprint needs.
///
/// The parts are written as netstrings (`<length>:<bytes>,`, the length
/// in bytes of UTF-8, in decimal), so no two lists of parts are written
/// the same way, and the fingerprint is the SHA-256 of what they make, as
/// 64 lower-case hex digits. A finding that points at no file has the
/// empty file.
pub(crate) fn fingerprints(report: &Report) -> Vec<String> {
    let mut seen: HashMap<(&str, &str), usize> = HashMap::new();
    report
        .checks()
        .iter()
        .map(|checked| {
            let file = file(checked);
            let before = seen.entry((checked.id(), file)).or_insert(0);
            let occurrence = *before;
            *before = occurrence.saturating_add(1);
            digest(&[
                TAG,
                report.name(),
                checked.id(),
                file,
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
        // printf '31:lunarlight-doctor/fingerprint/1,6:doctor,1:a,0:,1:0,' | shasum -a 256
        let mut report = Report::new("doctor");
        report.push("a", "A", Finding::ok("fine"));
        assert_eq!(
            fingerprints(&report),
            [digest(&[TAG, "doctor", "a", "", "0"])]
        );
        assert_eq!(
            digest(&[TAG, "doctor", "a", "", "0"]),
            "0c632b56a86c155274e1d430be1c911ea2a18f577437facfdf487357dcfaf31f"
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
    fn a_fingerprint_is_kept_while_the_line_and_the_sentences_change() {
        let at = |line, what: &str| {
            let mut report = Report::new("doctor");
            report.push(
                "disk",
                "Disk",
                Finding::warn(what, "means", "todo").at(Location::at_line("app.toml", line)),
            );
            fingerprints(&report)
        };
        assert_eq!(at(3, "81% full"), at(9, "82% full"));
    }

    #[test]
    fn the_doctor_the_check_and_the_file_each_tell_a_finding_apart() {
        let one = |name: &str, id: &str, file: Option<&str>| {
            let mut report = Report::new(name);
            let finding = Finding::ok("fine");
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
        let first = one("doctor", "a", Some("app.toml"));
        assert_ne!(first, one("other doctor", "a", Some("app.toml")));
        assert_ne!(first, one("doctor", "b", Some("app.toml")));
        assert_ne!(first, one("doctor", "a", Some("b.toml")));
        assert_ne!(first, one("doctor", "a", None));
        assert_eq!(one("doctor", "a", None), one("doctor", "a", Some("")));
        assert_eq!(first, one("doctor", "a", Some("app.toml")));
    }

    #[test]
    fn a_check_that_answers_again_about_one_file_is_counted() {
        let mut report = Report::new("doctor");
        let key =
            |line| Finding::fail("what", "means", "todo").at(Location::at_line("app.toml", line));
        report.push("key", "Key", key(1));
        report.push("key", "Key", Finding::ok("elsewhere"));
        report.push("key", "Key", key(2));
        report.push("other", "Other", key(3));
        let printed = fingerprints(&report);
        assert_eq!(printed[0], digest(&[TAG, "doctor", "key", "app.toml", "0"]));
        assert_eq!(printed[1], digest(&[TAG, "doctor", "key", "", "0"]));
        assert_eq!(printed[2], digest(&[TAG, "doctor", "key", "app.toml", "1"]));
        assert_eq!(
            printed[3],
            digest(&[TAG, "doctor", "other", "app.toml", "0"])
        );
        assert!(printed.iter().all(|one| one.len() == 64));
        assert!(printed.iter().all(|one| {
            one.chars()
                .all(|digit| matches!(digit, '0'..='9' | 'a'..='f'))
        }));
    }
}
