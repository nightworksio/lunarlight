use std::num::NonZeroUsize;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_secret::{Secret, SecretError, SecretText, Secrets};
use lunarlight_testkit::FakeSecrets;
use lunarlight_testkit::StoppedClock;
use lunarlight_testkit::answered;

use super::*;
use crate::{Redactor, Report};

fn shortest(characters: usize) -> NonZeroUsize {
    NonZeroUsize::new(characters).unwrap()
}

/// How values of at least `characters` are held, with everything else as it
/// ships.
fn holding(characters: usize) -> LearnedBuilder {
    Learned::builder(Redactor::builder(), shortest(characters))
}

fn learned(characters: usize) -> Learned {
    holding(characters).build()
}

/// A token of 40 characters, made of `seed`.
fn token(seed: &str) -> String {
    format!("tok_{}", seed.repeat(36_usize.div_ceil(seed.len())))
        .chars()
        .take(40)
        .collect()
}

/// `text` as `learned` redacts it, and the report.
fn redacted(learned: &Learned, text: &str) -> (String, Report) {
    let mut report = Report::default();
    let text = learned
        .redactor()
        .unwrap()
        .text_reported(text, &mut report)
        .into_owned();
    (text, report)
}

fn text(learned: &Learned, text: &str) -> String {
    redacted(learned, text).0
}

fn sending(value: &str) -> SecretText {
    SecretText::plain("Bearer ").and_secret(Secret::named("minted", value))
}

fn hours(hours: u64) -> Duration {
    Duration::from_secs(hours.saturating_mul(3600))
}

fn minutes(minutes: u64) -> Duration {
    Duration::from_secs(minutes.saturating_mul(60))
}

#[test]
fn a_kept_secret_and_each_of_its_lines_are_removed() {
    let learned = learned(8);
    let first = token("aB3");
    let second = token("Zq9");
    learned.keep(&Secret::named("KEY", format!("{first}\n{second}")));
    let (said, report) = redacted(&learned, &format!("a: {first} b: {second}."));
    assert_eq!(said, "a: [REDACTED] b: [REDACTED].");
    assert_eq!(report.count("known:KEY"), 2);
    assert_eq!(
        text(&learned, &format!("both: {first}\n{second}")),
        "both: [REDACTED]"
    );
}

#[test]
fn each_line_of_a_kept_secret_is_removed_whatever_ends_its_lines() {
    let [first, second, third, fourth] = ["aB3", "Zq9", "Kx7", "Mv2"].map(token);
    for (ends, name) in [
        (["\r", "\r", "\r"], "a lone carriage return"),
        (["\r\n", "\r\n", "\r\n"], "a carriage return and a newline"),
        (["\r", "\r\n", "\n"], "each of them"),
        (["\n\r", "\r\r", "\n\n"], "two in a row"),
    ] {
        let learned = learned(8);
        let [one, two, three] = ends;
        let value = format!("{first}{one}{second}{two}{third}{three}{fourth}{one}");
        learned.keep(&Secret::named("KEY", value.as_str()));
        let (said, report) = redacted(
            &learned,
            &format!("a: {first} b: {second} c: {third} d: {fourth}."),
        );
        assert_eq!(
            said, "a: [REDACTED] b: [REDACTED] c: [REDACTED] d: [REDACTED].",
            "{name}"
        );
        assert_eq!(report.count("known:KEY"), 4, "{name}");
        assert_eq!(
            text(&learned, &format!("whole: {value}")),
            "whole: [REDACTED]",
            "{name}"
        );
    }
}

#[test]
fn the_parts_of_a_secret_are_it_and_each_of_its_lines_by_its_name() {
    let shown = |value: &str| -> Vec<String> {
        parts(&Secret::named("KEY", value))
            .iter()
            .map(|part| part.expose().clone())
            .collect()
    };
    assert_eq!(shown("one"), ["one"]);
    assert_eq!(shown("a\rb"), ["a\rb", "a", "b"]);
    assert_eq!(shown("a\nb"), ["a\nb", "a", "b"]);
    assert_eq!(shown("a\r\nb"), ["a\r\nb", "a", "", "b"]);
    assert_eq!(
        shown("a\rb\r\nc\nd"),
        ["a\rb\r\nc\nd", "a", "b", "", "c", "d"]
    );
    assert_eq!(shown("a\n"), ["a\n", "a", ""]);
    assert_eq!(shown("\u{2028}a\u{85}b"), ["\u{2028}a\u{85}b"]);
    assert!(
        parts(&Secret::named("KEY", "a\rb"))
            .iter()
            .all(|part| part.name() == Some("KEY"))
    );
}

#[test]
fn a_value_shorter_than_the_shortest_is_left_and_a_lower_shortest_removes_it() {
    let pin = ["4", "7", "1", "9", "2", "6"].concat();
    let line = format!("the pin {pin} is shown");
    for (characters, said) in [
        (8, line.clone()),
        (6, "the pin [REDACTED] is shown".to_owned()),
        (7, line.clone()),
    ] {
        let learned = learned(characters);
        learned.keep(&Secret::named("PIN", pin.as_str()));
        assert_eq!(text(&learned, &line), said, "{characters}");
    }
}

#[test]
fn a_blank_value_is_not_kept_and_a_value_is_kept_once_by_its_first_name() {
    let learned = learned(1);
    learned.keep(&Secret::named("BLANK", "  "));
    assert_eq!(text(&learned, "a  b"), "a  b");
    let value = token("x1");
    learned.keep(&Secret::named("FIRST", value.as_str()));
    learned.keep(&Secret::named("SECOND", value.as_str()));
    assert_eq!(redacted(&learned, &value).1.count("known:FIRST"), 1);
    assert!(format!("{learned:?}").contains("values: [(\"[REDACTED:FIRST]\", Ever)]"));
}

#[test]
fn a_value_inside_a_longer_one_leaves_nothing_of_the_longer_behind() {
    let learned = learned(8);
    let short = token("mN4");
    let long = format!("{short}-and-more");
    learned.keep(&Secret::named("SHORT", short.as_str()));
    learned.keep(&Secret::named("LONG", long.as_str()));
    let (said, report) = redacted(&learned, &format!("{long} {short}"));
    assert_eq!(said, "[REDACTED] [REDACTED]");
    assert_eq!(report.total(), 2, "{report:?}");
}

#[test]
fn a_value_a_text_carries_is_removed_by_every_clone() {
    let learned = learned(8);
    let value = token("Pk7");
    let hook = token("w2W");
    let url = SecretText::plain("https://hooks.example/").and_secret(Secret::new(hook.as_str()));
    let clone = learned.clone();
    clone.sent(&sending(&value));
    clone.sent(&url);
    assert_eq!(
        text(&learned, &format!("refused {value} at {hook}; Bearer")),
        "refused [REDACTED] at [REDACTED]; Bearer"
    );
}

#[test]
fn a_value_sent_and_then_kept_is_kept_and_never_let_go() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let value = token("Ev1");
    learned.sent(&sending(&value));
    learned.keep(&Secret::named("KEPT", value.as_str()));
    clock.advance(hours(48));
    learned.sent(&sending(&token("Fl2")));
    assert_eq!(redacted(&learned, &value).1.count("known:KEPT"), 1);
    learned.sent(&sending(&value));
    assert_eq!(redacted(&learned, &value).1.count("known:KEPT"), 1);
}

#[test]
fn a_value_known_by_its_sending_is_held_until_a_day_after_it_was_last_sent() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let used = token("Us3");
    let left = token("Lf4");
    learned.sent(&sending(&used));
    learned.sent(&sending(&left));
    learned.sent(&sending(&left));
    learned.sent(&SecretText::secret(Secret::new(" ")));
    clock.advance(hours(23));
    learned.sent(&sending(&used));
    clock.advance(hours(1));
    learned.sent(&sending(&token("Nw5")));
    assert_eq!(text(&learned, &left), "[REDACTED]", "held through its time");
    clock.advance(Duration::from_secs(1));
    assert_eq!(text(&learned, &left), left);
    assert_eq!(text(&learned, &used), "[REDACTED]");
    assert!(format!("{learned:?}").contains("timed: true"));
}

#[test]
fn a_value_is_held_as_long_as_the_caller_says() {
    let clock = StoppedClock::default();
    let learned = holding(8)
        .timed(clock.clone())
        .retained(Duration::from_mins(5))
        .margin(Duration::from_mins(1))
        .build();
    let sent = token("Rt1");
    learned.sent(&sending(&sent));
    let minted = token("Rt2");
    learned.keep_until(&Secret::new(minted.as_str()), Timestamp::UNIX_EPOCH);
    clock.advance(minutes(1));
    assert_eq!(
        text(&learned, &format!("{sent} {minted}")),
        "[REDACTED] [REDACTED]"
    );
    clock.advance(Duration::from_secs(1));
    assert_eq!(
        text(&learned, &format!("{sent} {minted}")),
        format!("[REDACTED] {minted}")
    );
    clock.advance(Duration::from_secs(4 * 60 - 1));
    assert_eq!(text(&learned, &sent), "[REDACTED]");
    clock.advance(Duration::from_secs(1));
    assert_eq!(text(&learned, &sent), sent);
}

#[test]
fn an_untimed_value_is_never_let_go_however_many_are_sent() {
    let learned = learned(8);
    let first = token("Fs7");
    learned.sent(&sending(&first));
    learned.keep_until(&Secret::new(token("Fs8").as_str()), Timestamp::UNIX_EPOCH);
    for index in 0..64 {
        learned.sent(&sending(&format!("{}{index:05}", token("Mn8"))));
    }
    assert_eq!(text(&learned, &first), "[REDACTED]");
    assert_eq!(text(&learned, &token("Fs8")), "[REDACTED]");
    assert!(format!("{learned:?}").contains("timed: false"));
}

#[test]
fn an_expiring_value_is_held_until_its_expiry_and_a_margin_and_let_go_as_text_is_redacted_or_sent()
{
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let expires = Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1);
    let value = token("Ex1");
    learned.keep_until(&Secret::named("app", value.as_str()), expires);
    clock.advance(minutes(70));
    assert_eq!(text(&learned, &value), "[REDACTED]");
    clock.advance(minutes(1));
    assert_eq!(text(&learned, &value), value, "let go as text is redacted");
    let other = token("Ex2");
    learned.keep_until(
        &Secret::named("app", other.as_str()),
        expires + SignedDuration::from_hours(1),
    );
    clock.advance(minutes(60));
    learned.sent(&sending(&token("Ex3")));
    assert!(
        !format!("{learned:?}").contains("[REDACTED:app]"),
        "let go as a value is sent"
    );
}

#[test]
fn a_secret_that_carries_its_expiry_is_kept_a_margin_past_it_and_no_longer() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let expires = Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1);
    let value = token("Ce1");
    let lines = format!("{}\n{}", token("Cl1"), token("Cl2"));
    learned.keep(&Secret::named("app", value.as_str()).with_expires(expires));
    learned.keep(&Secret::named("key", lines.as_str()).with_expires(expires));
    clock.advance(minutes(70));
    assert_eq!(
        text(&learned, &value),
        "[REDACTED]",
        "held through its time"
    );
    assert_eq!(text(&learned, &token("Cl2")), "[REDACTED]", "and its lines");
    clock.advance(Duration::from_secs(1));
    assert_eq!(text(&learned, &value), value);
    assert_eq!(text(&learned, &token("Cl1")), token("Cl1"));
}

#[test]
fn a_sent_secret_that_carries_its_expiry_is_held_a_margin_past_it_however_often_it_is_sent() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let expires = Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1);
    let value = token("Se1");
    let minted = Secret::named("minted", value.as_str()).with_expires(expires);
    let sent = || SecretText::plain("Bearer ").and_secret(minted.clone());
    learned.sent(&sent());
    clock.advance(minutes(50));
    learned.sent(&sent());
    clock.advance(minutes(20));
    assert_eq!(
        text(&learned, &value),
        "[REDACTED]",
        "held through its time"
    );
    clock.advance(Duration::from_secs(1));
    assert_eq!(text(&learned, &value), value, "not a day after it was sent");
}

#[test]
fn a_secret_without_its_clock_is_kept_and_sent_for_good_whatever_it_carries() {
    let learned = learned(8);
    let kept = token("Nc1");
    let sent = token("Nc2");
    learned.keep(&Secret::new(kept.as_str()).with_expires(Timestamp::UNIX_EPOCH));
    learned.sent(&SecretText::secret(
        Secret::new(sent.as_str()).with_expires(Timestamp::UNIX_EPOCH),
    ));
    assert_eq!(text(&learned, &kept), "[REDACTED]");
    assert_eq!(text(&learned, &sent), "[REDACTED]");
}

#[test]
fn an_expiry_past_the_last_time_there_is_holds_a_value_for_as_long_as_the_process_runs() {
    let clock = StoppedClock::at(Timestamp::MAX);
    let learned = holding(8).timed(clock.clone()).build();
    learned.sent(&sending(&token("Mx1")));
    learned.keep_until(&Secret::new(token("Mx2").as_str()), Timestamp::MAX);
    assert_eq!(
        format!("{learned:?}").matches("Ever").count(),
        2,
        "{learned:?}"
    );
}

#[test]
fn a_longer_hold_wins_and_a_shorter_one_changes_nothing() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let value = token("Hd1");
    learned.sent(&SecretText::secret(Secret::named("SOON", value.as_str())));
    clock.advance(hours(1));
    learned.sent(&SecretText::secret(Secret::named("LATER", value.as_str())));
    learned.keep_until(
        &Secret::named("SOONER", value.as_str()),
        Timestamp::UNIX_EPOCH,
    );
    assert_eq!(redacted(&learned, &value).1.count("known:LATER"), 1);
}

#[test]
fn a_value_kept_with_its_expiry_keeps_it_when_it_is_sent_again_without_one() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let expires = Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1);
    let value = token("Ks1");
    learned.keep_until(&Secret::named("app", value.as_str()), expires);
    clock.advance(minutes(50));
    learned.sent(&sending(&value));
    clock.advance(minutes(20));
    let (said, report) = redacted(&learned, &value);
    assert_eq!(said, "[REDACTED]", "held through its time");
    assert_eq!(report.count("known:app"), 1, "by the name it was kept by");
    clock.advance(Duration::from_secs(1));
    assert_eq!(text(&learned, &value), value, "not a day after it was sent");
}

#[test]
fn a_value_sent_with_its_expiry_keeps_it_when_it_is_sent_again_without_one() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let expires = Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1);
    let value = token("Sw1");
    let minted = Secret::named("minted", value.as_str()).with_expires(expires);
    learned.sent(&SecretText::secret(minted));
    clock.advance(minutes(50));
    learned.sent(&sending(&value));
    clock.advance(minutes(20));
    assert_eq!(text(&learned, &value), "[REDACTED]");
    clock.advance(Duration::from_secs(1));
    assert_eq!(text(&learned, &value), value);
}

#[test]
fn the_latest_expiry_a_value_was_learned_with_is_the_one_kept_to() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let value = token("Lt1");
    let secret = Secret::named("app", value.as_str());
    learned.keep_until(
        &secret,
        Timestamp::UNIX_EPOCH + SignedDuration::from_hours(2),
    );
    learned.keep_until(
        &secret,
        Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1),
    );
    clock.advance(minutes(100));
    learned.sent(&sending(&value));
    clock.advance(minutes(30));
    assert_eq!(
        text(&learned, &value),
        "[REDACTED]",
        "two hours and the margin"
    );
    clock.advance(Duration::from_secs(1));
    assert_eq!(text(&learned, &value), value);
}

#[test]
fn a_value_sent_before_its_expiry_was_known_keeps_the_day_it_was_given() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let value = token("Bk1");
    learned.sent(&sending(&value));
    learned.keep_until(
        &Secret::named("app", value.as_str()),
        Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1),
    );
    clock.advance(hours(2));
    learned.sent(&sending(&value));
    clock.advance(hours(22));
    assert_eq!(text(&learned, &value), "[REDACTED]", "held through its day");
    clock.advance(Duration::from_secs(1));
    assert_eq!(
        text(&learned, &value),
        value,
        "and not a day past this send"
    );
}

#[test]
fn past_the_crowded_count_every_live_value_is_still_removed_and_said_once() {
    let clock = StoppedClock::default();
    let learned = holding(8)
        .timed(clock.clone())
        .crowded_past(shortest(3))
        .build();
    let values: Vec<String> = (0..4)
        .map(|index| format!("{}{index}", token("Cr1")))
        .collect();
    for value in &values[..3] {
        learned.sent(&sending(value));
    }
    assert_eq!(learned.crowded(), None, "three are not more than three");
    learned.sent(&sending(&values[3]));
    assert_eq!(learned.crowded(), Some(4));
    assert_eq!(learned.crowded(), None, "said once");
    for value in &values {
        assert_eq!(text(&learned, value), "[REDACTED]");
    }
    clock.advance(hours(25));
    assert_eq!(text(&learned, &values[0]), values[0]);
    for value in &values[..2] {
        learned.sent(&sending(value));
    }
    assert_eq!(
        learned.crowded(),
        None,
        "not crowded once the expired ones went"
    );
    for value in &values[2..] {
        learned.sent(&sending(value));
    }
    assert_eq!(learned.crowded(), Some(4), "crowded again, and said again");
}

#[test]
fn the_default_count_of_many_is_four_thousand_and_ninety_six() {
    assert_eq!(Learned::MANY_VALUES.get(), 4096);
    assert_eq!(Learned::MARGIN, Duration::from_mins(10));
    assert_eq!(Learned::RETAINED, Duration::from_hours(24));
    assert!(format!("{:?}", learned(8)).contains("many: 4096"));
}

#[test]
fn a_learner_says_how_many_are_many_and_every_clone_says_the_same() {
    assert_eq!(learned(8).many(), Learned::MANY_VALUES);
    assert_eq!(holding(8).many(), Learned::MANY_VALUES);
    let holding = holding(8).crowded_past(shortest(3));
    assert_eq!(holding.many(), shortest(3));
    let learned = holding.build();
    assert_eq!(learned.many(), shortest(3));
    learned.keep(&Secret::new(token("Mn1")));
    assert_eq!(learned.clone().many(), shortest(3), "held, not counted");
}

#[test]
fn a_redactor_is_built_again_only_where_the_values_changed() {
    let clock = StoppedClock::default();
    let learned = holding(8).timed(clock.clone()).build();
    let first = token("Op1");
    learned.keep(&Secret::new(first.as_str()));
    let built = learned.redactor().unwrap();
    assert!(built.shares(&learned.redactor().unwrap()));
    learned.keep(&Secret::new(first.as_str()));
    assert!(built.shares(&learned.redactor().unwrap()));
    clock.advance(hours(48));
    assert!(
        built.shares(&learned.redactor().unwrap()),
        "nothing was let go"
    );
    let second = token("Op2");
    learned.sent(&sending(&second));
    let again = learned.redactor().unwrap();
    assert!(!built.shares(&again));
    assert_eq!(
        again.text(&format!("{second} {first}")),
        "[REDACTED] [REDACTED]"
    );
}

#[test]
fn rules_no_redactor_can_be_made_of_are_refused_and_not_kept() {
    let learned = Learned::builder(Redactor::builder().marker(""), shortest(8)).build();
    assert!(matches!(learned.redactor(), Err(RuleError::Marker { .. })));
    assert!(matches!(learned.redactor(), Err(RuleError::Marker { .. })));
}

#[test]
fn the_rules_given_are_kept_beside_what_is_learned() {
    let fixed = token("Fx1");
    let learned = Learned::builder(
        Redactor::builder()
            .marker("[GONE]")
            .known(vec![Secret::new(fixed.as_str())]),
        shortest(8),
    )
    .build();
    let value = token("Fx2");
    learned.keep(&Secret::new(value.as_str()));
    assert_eq!(text(&learned, &format!("{fixed} {value}")), "[GONE] [GONE]");
}

#[test]
fn a_spelled_value_is_removed_in_every_spelling() {
    let learned = learned(8);
    let value = format!("{}/+=", token("Sp1"));
    learned.keep(&Secret::new(value.as_str()));
    let base64 = crate::Spelling::Base64.of(&value);
    assert_eq!(text(&learned, &base64), base64);
    // A value escaped in a URL is removed spelled or not.
    let url = lunarlight_encoding::percent::encode(
        value.as_bytes(),
        lunarlight_encoding::percent::Kept::UNRESERVED,
    );
    assert_eq!(text(&learned, &url), "[REDACTED]");
    let learned = holding(8).spelled().build();
    learned.keep(&Secret::new(value.as_str()));
    for spelling in crate::Spelling::ALL {
        assert_eq!(
            text(&learned, &spelling.of(&value)),
            "[REDACTED]",
            "{}",
            spelling.name()
        );
    }
}

#[test]
fn a_gate_holds_every_value_of_at_least_the_shortest_length() {
    let learned = learned(8);
    let value = token("Gt1");
    learned.keep(&Secret::new(value.as_str()));
    learned.keep(&Secret::new("short"));
    let gate = learned.gate().unwrap();
    assert!(gate.finds(crate::Spelling::Base64.of(&value).as_bytes()));
    assert!(!gate.finds(b"short"));
    assert_eq!(format!("{gate:?}"), "Gate { secrets: 1, .. }");
}

#[test]
fn a_learned_value_is_shown_by_its_name_and_never_by_itself() {
    let learned = learned(8);
    let value = token("Db1");
    learned.keep(&Secret::named("TOKEN", value.as_str()));
    let shown = format!("{learned:?}");
    assert!(shown.contains("(\"[REDACTED:TOKEN]\", Ever)"), "{shown}");
    assert!(!shown.contains(&value), "{shown}");
}

#[test]
fn each_secret_read_through_kept_secrets_is_held() {
    let value = token("Rd5");
    let secrets = FakeSecrets::default().with("TOKEN", &value);
    let learned = learned(8);
    let kept = Kept::new(&secrets, &learned);
    assert_eq!(
        answered(kept.get("TOKEN"))
            .unwrap()
            .map(|secret| secret.expose().clone()),
        Ok(value.clone())
    );
    assert_eq!(
        answered(kept.get("UNSET")).unwrap(),
        Err(SecretError::Missing {
            name: "UNSET".to_owned()
        })
    );
    assert_eq!(redacted(&learned, &value).1.count("known:TOKEN"), 1);
    let shown = format!("{kept:?}");
    assert!(shown.starts_with("Kept { learned: Learned {"), "{shown}");
    assert!(!shown.contains(&value), "{shown}");
}

#[test]
fn how_values_are_held_is_shown_and_no_value_the_rules_know_is() {
    let value = token("Bd1");
    let known = Redactor::builder().known(vec![Secret::named("TOKEN", value.as_str())]);
    let holding = Learned::builder(known, shortest(8));
    let shown = format!("{holding:?}");
    assert!(shown.starts_with("LearnedBuilder { rules: Builder {"));
    assert!(shown.contains("[REDACTED:TOKEN]") && !shown.contains(&value));
    assert!(shown.contains("shortest: 8, many: 4096, margin: "));
    assert!(shown.ends_with("spelled: false, timed: false }"));
    let timed = holding.spelled().timed(StoppedClock::default());
    assert!(format!("{timed:?}").ends_with("spelled: true, timed: true }"));
}

/// Two built alike share none of what is learned, as two clones do.
#[test]
fn each_building_holds_values_of_its_own() {
    let holding = holding(8);
    let (one, other) = (holding.clone().build(), holding.build());
    let value = token("Bd2");
    one.keep(&Secret::new(value.as_str()));
    assert_eq!(text(&one.clone(), &value), "[REDACTED]");
    assert_eq!(text(&other, &value), value);
}

#[test]
fn no_value_is_let_go_at_the_last_instant_there_is_and_it_is_at_the_one_before() {
    let clock = StoppedClock::at(Timestamp::MAX);
    let learned = holding(8).timed(clock.clone()).build();
    let value = token("Lt1");
    learned.keep_until(&Secret::new(value.as_str()), Timestamp::UNIX_EPOCH);
    assert_eq!(text(&learned, &value), "[REDACTED]");
    clock.set(Timestamp::MAX - Duration::from_nanos(1));
    assert_eq!(text(&learned, &value), value);
}

#[test]
fn a_value_sent_while_the_clock_tells_no_time_is_held_for_good() {
    let first = Timestamp::MIN + Duration::from_nanos(1);
    for (now, held) in [
        (Timestamp::MIN, true),
        (first, false),
        (Timestamp::MAX, true),
    ] {
        let clock = StoppedClock::at(now);
        let learned = holding(8).timed(clock.clone()).build();
        let value = token("Nt1");
        learned.sent(&sending(&value));
        clock.set(Timestamp::UNIX_EPOCH);
        assert_eq!(text(&learned, &value) == "[REDACTED]", held, "{now}");
    }
}

/// A redactor of other values than are held would leave one of them in every
/// text from then on.
#[test]
fn what_was_built_is_kept_only_where_nothing_was_learned_since() {
    let learned = learned(8);
    let (first, second) = (token("Ch1"), token("Ch2"));
    learned.keep(&Secret::new(first.as_str()));
    let changes = learned.held().changes;
    let stale = learned.redactor().unwrap();
    learned.keep(&Secret::new(second.as_str()));
    learned.held().keep(&stale, changes);
    assert_eq!(text(&learned, &second), "[REDACTED]");
    let built = learned.redactor().unwrap();
    assert!(built.shares(&learned.redactor().unwrap()));
    assert!(!built.shares(&stale));
}

#[test]
fn a_value_is_learned_and_asked_about_while_a_redactor_is_built() {
    let learned = learned(8);
    let value = token("Bl1");
    let building = learned.0.building.lock().unwrap();
    learned.keep(&Secret::new(value.as_str()));
    learned.sent(&sending(&value));
    assert_eq!(learned.crowded(), None);
    assert!(learned.gate().unwrap().finds(value.as_bytes()));
    drop(building);
    assert_eq!(text(&learned, &value), "[REDACTED]");
}

#[test]
fn two_values_spelled_alike_are_named_by_the_one_learned_first() {
    let plain = token("Sp1");
    let spelled = crate::Spelling::Base64.of(&plain);
    for (first, second) in [(&plain, &spelled), (&spelled, &plain)] {
        let learned = holding(8).spelled().build();
        learned.keep(&Secret::named("FIRST", first.as_str()));
        learned.keep(&Secret::named("SECOND", second.as_str()));
        let names = learned.held().known();
        assert_eq!(names.first().and_then(Secret::name), Some("FIRST"));
        assert_eq!(names.last().and_then(Secret::name), Some("SECOND"));
    }
}

#[test]
fn a_value_held_is_told_from_another_by_its_text_alone() {
    let known = |name: &'static str, value: &str| Known(Secret::named(name, value));
    assert!(known("A", "one") == known("B", "one"));
    assert!(known("A", "one") != known("A", "two"));
    assert!(known("B", "one") < known("A", "two"));
}

#[test]
fn a_poisoned_lock_still_holds_every_value() {
    let learned = learned(8);
    let value = token("Ps1");
    learned.keep(&Secret::new(value.as_str()));
    let poisoner = learned.clone();
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _held = poisoner.held();
        let _building = poisoner.0.building.lock();
        panic!("poisoned");
    }));
    assert!(caught.is_err());
    assert_eq!(text(&learned, &value), "[REDACTED]");
}
