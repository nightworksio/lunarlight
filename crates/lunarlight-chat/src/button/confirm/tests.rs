use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{discord, matrix, secret, slack};
use crate::{Button, Kind, Target};

fn sure() -> Confirm {
    Confirm::new(
        "  Merge\n it? ",
        " Merges *#12*.\nNo one is asked again. ",
        "Merge ",
        "Not now",
    )
    .unwrap()
}

fn merge(style: Style) -> Button {
    Button::action("Merge", "merge", style).unwrap()
}

/// The elements Slack is sent of `buttons`.
fn elements(buttons: &[Button]) -> Json {
    let block = super::super::slack(buttons).unwrap().compact();
    serde_json::from_str::<Json>(&block).unwrap()["elements"].clone()
}

#[test]
fn a_dialog_is_folded_but_for_what_it_says() {
    let sure = sure();
    assert_eq!(sure.title(), "Merge it?");
    assert_eq!(sure.text(), "Merges *#12*.\nNo one is asked again.");
    assert_eq!((sure.yes(), sure.no()), ("Merge", "Not now"));
}

#[test]
fn each_part_of_a_dialog_is_held_to_what_slack_takes() {
    let of = |chars: usize| "\u{e9}".repeat(chars);
    let refused = |made: Result<Confirm, Error>| {
        let error = made.unwrap_err();
        assert_eq!(error.reason(), Kind::BadButton);
        error.sizes()
    };
    let (title, text, label) = (
        MOST_CONFIRM_TITLE_CHARS,
        MOST_CONFIRM_TEXT_CHARS,
        MOST_CONFIRM_LABEL_CHARS,
    );
    assert_eq!((title, text, label), (100, 300, 30));
    let whole = Confirm::new(&of(title), &of(text), &of(label), &of(label)).unwrap();
    assert_eq!(whole.text(), of(text));
    assert_eq!(
        refused(Confirm::new(&of(title + 1), "a", "a", "a")),
        Some((title + 1, title))
    );
    assert_eq!(
        refused(Confirm::new("a", &of(text + 1), "a", "a")),
        Some((text + 1, text))
    );
    assert_eq!(
        refused(Confirm::new("a", "a", &of(label + 1), "a")),
        Some((label + 1, label))
    );
    assert_eq!(
        refused(Confirm::new("a", "a", "a", &of(label + 1))),
        Some((label + 1, label))
    );
    for [title, text, yes, no] in [
        [" ", "a", "a", "a"],
        ["a", "\n", "a", "a"],
        ["a", "a", "", "a"],
        ["a", "a", "a", "\t"],
    ] {
        assert_eq!(refused(Confirm::new(title, text, yes, no)), None);
    }
}

#[test]
fn slack_asks_before_a_press_is_sent() {
    let asking = merge(Style::Primary).confirm(sure()).unwrap();
    assert_eq!(asking.confirms(), Some(&sure()));
    assert_eq!(asking.id(), Some("merge"));
    assert_eq!(asking.style(), Some(Style::Primary));
    let drops = merge(Style::Danger).confirm(sure()).unwrap();
    let plain = |text: &str| json!({ "type": "plain_text", "text": text });
    let mut dialog = json!({
        "title": plain("Merge it?"),
        "text": plain("Merges *#12*.\nNo one is asked again."),
        "confirm": plain("Merge"),
        "deny": plain("Not now"),
    });
    let written = elements(&[asking, drops, merge(Style::Primary)]);
    assert_eq!(written[0]["confirm"], dialog);
    dialog["style"] = json!("danger");
    assert_eq!(written[1]["confirm"], dialog);
    assert_eq!(written[2].get("confirm"), None);
}

#[test]
fn a_dialog_and_a_value_are_each_kept_beside_the_other() {
    let first = merge(Style::Primary).confirm(sure()).unwrap();
    let first = first.plain_value("12").unwrap();
    let last = merge(Style::Primary).plain_value("12").unwrap();
    assert_eq!(first, last.confirm(sure()).unwrap());
    assert_eq!(first.confirms(), Some(&sure()));
    assert_eq!(first.carries(), Some("12"));
}

#[test]
fn a_dialog_is_an_action_s_and_slack_s_alone() {
    let link = Button::link("Read", "https://example.org").unwrap();
    assert_eq!(link.confirms(), None);
    assert_eq!(link.confirm(sure()).unwrap_err().reason(), Kind::BadButton);
    let asking = [merge(Style::Primary).confirm(sure()).unwrap()];
    assert_eq!(slack().held_buttons(&asking).unwrap(), asking);
    let teams = Target::teams_bot("https://smba.example", secret("t"), "19:abc").unwrap();
    for target in [discord(), teams, matrix()] {
        let error = target.held_buttons(&asking).unwrap_err();
        assert_eq!(
            (error.reason(), error.vendor()),
            (Kind::Unsupported, Some(target.vendor()))
        );
    }
}
