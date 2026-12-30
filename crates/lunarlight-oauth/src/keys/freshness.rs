//! How long an answer may be kept, as its `Cache-Control` says (RFC 9111).

use std::time::Duration;

use lunarlight_http::Headers;

/// What a list's part and a number may have around them.
const SPACE: [char; 2] = [' ', '\t'];

/// How long an answer with `headers` is fresh for whoever keeps it for
/// itself: its `max-age` (RFC 9111, section 5.2.2.1), less the `Age` it
/// spent in a cache on the way (section 5.1).
///
/// None at all where it says nothing, `no-cache` or `no-store`, or a
/// `max-age` that is no number. Of two that differ the least is taken, as
/// section 4.2.1 has an answer that contradicts itself be read as stale. An
/// `s-maxage` is for a cache many share, and is not read.
///
/// The field is cut at every `,`, one inside a quoted argument among them.
/// An argument may so be read as a directive of its own, which the caller's
/// least and most hold as they hold any other.
pub(crate) fn of(headers: &Headers) -> Duration {
    let mut fresh: Option<Duration> = None;
    for field in headers.all("cache-control") {
        for directive in field.expose().split(',') {
            let (name, argument) = directive.split_once('=').unwrap_or((directive, ""));
            let said = match name.trim_matches(SPACE).to_ascii_lowercase().as_str() {
                "max-age" => seconds(argument),
                "no-cache" | "no-store" => Duration::ZERO,
                _ => continue,
            };
            fresh = Some(fresh.map_or(said, |fresh| fresh.min(said)));
        }
    }
    let age = headers
        .get("age")
        .map_or(Duration::ZERO, |age| seconds(&age.expose()));
    fresh.unwrap_or_default().saturating_sub(age)
}

/// The seconds `text` writes in digits, in quotes or without, as a
/// recipient takes either (RFC 9111, section 5.2); none where it writes no
/// number, and the most there are for one too large to be held (section
/// 1.2.2).
fn seconds(text: &str) -> Duration {
    let text = text.trim_matches(SPACE);
    let digits = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Duration::ZERO;
    }
    Duration::from_secs(digits.parse().unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(fields: &[(&str, &str)]) -> u64 {
        of(&Headers::received(fields.iter().copied())).as_secs()
    }

    #[test]
    fn a_max_age_is_read_in_any_case_and_quoted() {
        for (field, seconds) in [
            ("max-age=600", 600),
            ("public, max-age=600, must-revalidate", 600),
            ("Public,\tMAX-AGE = 600 ,x=y", 600),
            ("max-age=\"600\"", 600),
            ("max-age=0600", 600),
            ("max-age=0", 0),
            ("max-age=99999999999999999999999", u64::MAX),
        ] {
            assert_eq!(fresh(&[("Cache-Control", field)]), seconds, "{field}");
        }
    }

    #[test]
    fn an_answer_that_says_nothing_to_use_is_not_fresh() {
        for field in [
            "",
            "public",
            "s-maxage=600",
            "max-age",
            "max-age=",
            "max-age=\"600",
            "max-age=600\"",
            "max-age=-600",
            "max-age=6e2",
            "max-age=ten",
            "no-store, max-age=600",
            "max-age=600, No-Cache",
            "max-age=600, max-age=ten",
        ] {
            assert_eq!(fresh(&[("Cache-Control", field)]), 0, "{field}");
        }
        assert_eq!(fresh(&[]), 0);
    }

    #[test]
    fn of_two_that_differ_the_least_is_taken_across_fields() {
        assert_eq!(fresh(&[("Cache-Control", "max-age=60, max-age=600")]), 60);
        assert_eq!(
            fresh(&[
                ("Cache-Control", "max-age=600"),
                ("cache-control", "max-age=60")
            ]),
            60
        );
    }

    #[test]
    fn the_time_spent_in_a_cache_is_taken_off() {
        let aged = |age| fresh(&[("Cache-Control", "max-age=600"), ("Age", age)]);
        assert_eq!(aged("100"), 500);
        assert_eq!(aged(" 100"), 500);
        assert_eq!(aged("600"), 0);
        assert_eq!(aged("601"), 0);
        assert_eq!(aged("old"), 600);
        assert_eq!(fresh(&[("Age", "100")]), 0);
    }
}
