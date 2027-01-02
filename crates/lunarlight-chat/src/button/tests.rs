use super::*;
use crate::testing::{discord, matrix, secret, slack};

#[test]
fn a_label_is_one_line_within_its_bound() {
    let button = Button::link("  Read\n the  notes ", "https://example.org").unwrap();
    assert_eq!(button.label(), "Read the notes");
    assert_eq!(button.url(), Some("https://example.org"));
    assert_eq!(button.id(), None);
    assert_eq!(button.style(), None);
    assert_eq!(button.carries(), None);
    let longest = "é".repeat(MOST_BUTTON_LABEL_CHARS);
    assert!(Button::link(&longest, "https://example.org").is_ok());
    let past = Some((MOST_BUTTON_LABEL_CHARS + 1, MOST_BUTTON_LABEL_CHARS));
    for (label, sizes) in [(" \n ", None), (&format!("{longest}é"), past)] {
        let error = Button::link(label, "https://example.org").unwrap_err();
        assert_eq!((error.reason(), error.sizes()), (Kind::BadButton, sizes));
        let error = Button::action(label, "go", Style::Primary).unwrap_err();
        assert_eq!((error.reason(), error.sizes()), (Kind::BadButton, sizes));
    }
}

#[test]
fn a_link_is_a_web_address_of_any_length() {
    let long = linked(MOST_SLACK_BUTTON_URL_CHARS + 1);
    assert_eq!(
        long.url().map(str::len),
        Some(MOST_SLACK_BUTTON_URL_CHARS + 1)
    );
    for url in ["ftp://example.org", "https://example.org/<a>"] {
        let error = Button::link("Go", url).unwrap_err();
        assert_eq!(error.reason(), Kind::BadButton, "{url}");
        assert_eq!(error.sizes(), None);
    }
}

/// A link button whose URL is `chars` characters.
fn linked(chars: usize) -> Button {
    let start = "https://e.org/";
    let url = format!("{start}{}", "a".repeat(chars.saturating_sub(start.len())));
    Button::link("Go", &url).unwrap()
}

#[test]
fn a_link_is_held_to_the_length_its_own_vendor_takes() {
    assert_eq!(Vendor::Discord.most_button_url(), Some(512));
    assert_eq!(Vendor::Slack.most_button_url(), Some(3_000));
    for vendor in [
        Vendor::Teams,
        Vendor::Matrix,
        Vendor::Mastodon,
        Vendor::Ntfy,
        Vendor::Gotify,
        Vendor::Apprise,
        Vendor::Webhook,
    ] {
        assert_eq!(vendor.most_button_url(), None, "{vendor:?}");
    }
    for (target, most) in [
        (discord(), MOST_DISCORD_BUTTON_URL_CHARS),
        (slack(), MOST_SLACK_BUTTON_URL_CHARS),
    ] {
        for chars in [most - 1, most] {
            let held = target.held_buttons(&[linked(chars)]).unwrap();
            assert_eq!(held, [linked(chars)]);
        }
        let error = target.held_buttons(&[linked(most + 1)]).unwrap_err();
        assert_eq!(error.reason(), Kind::BadButton);
        assert_eq!(error.vendor(), Some(target.vendor()));
        assert_eq!(error.sizes(), Some((most + 1, most)));
        // An action opens no address, and is of no length.
        let go = Button::action("Go", "go", Style::Primary).unwrap();
        assert!(target.held_buttons(&[go, linked(most)]).is_ok());
    }
    // Teams bounds the card, and not the address on it.
    let hook = Target::teams_webhook(secret("https://example.org/hook")).unwrap();
    let long = linked(MOST_SLACK_BUTTON_URL_CHARS + 1);
    assert!(hook.held_buttons(std::slice::from_ref(&long)).is_ok());
    let post = crate::Post::new("t", "").unwrap().button(long);
    assert_eq!(hook.cut(&post).unwrap().len(), 1);
    let narrow = hook.limits(crate::Limits::new().message(MOST_SLACK_BUTTON_URL_CHARS));
    let error = narrow.cut(&post).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    let (size, most) = error.sizes().unwrap();
    assert!(size > most, "{size}");
    assert_eq!(most, MOST_SLACK_BUTTON_URL_CHARS);
}

#[test]
fn an_action_s_id_is_one_word_of_any_script_within_its_bound() {
    let button = Button::action("Go", "go:now", Style::Danger).unwrap();
    assert_eq!(button.id(), Some("go:now"));
    assert_eq!(button.style(), Some(Style::Danger));
    assert_eq!(button.url(), None);
    // It is counted in characters, whatever bytes each is written in.
    for id in [
        "a",
        "\u{e9}",
        "\u{43e}\u{442}\u{43a}\u{440}\u{44b}\u{442}\u{44c}:\u{2713}",
        &"\u{e9}".repeat(MOST_BUTTON_ID_CHARS - 1),
        &"\u{e9}".repeat(MOST_BUTTON_ID_CHARS),
    ] {
        let button = Button::action("Go", id, Style::Primary).unwrap();
        assert_eq!(button.id(), Some(id));
    }
    for id in [
        "",
        "a b",
        " a",
        "a\tb",
        "a\nb",
        "a\u{0}b",
        "a\u{7f}b",
        "a\u{85}b",
        "a\u{a0}b",
        "a\u{2028}b",
        "a\u{3000}b",
        &"a".repeat(MOST_BUTTON_ID_CHARS + 1),
    ] {
        let error = Button::action("Go", id, Style::Primary).unwrap_err();
        assert_eq!(error.reason(), Kind::BadButton, "{id:?}");
        assert_eq!(error.sizes(), None);
    }
}

/// An action whose id is `chars` characters, each of two bytes.
fn acting(chars: usize) -> Button {
    Button::action("Go", &"\u{e9}".repeat(chars), Style::Primary).unwrap()
}

#[test]
fn an_action_s_id_is_held_to_the_length_its_own_vendor_takes() {
    assert_eq!(Vendor::Discord.most_button_id(), 100);
    for vendor in [
        Vendor::Slack,
        Vendor::Teams,
        Vendor::Matrix,
        Vendor::Mastodon,
        Vendor::Ntfy,
        Vendor::Gotify,
        Vendor::Apprise,
        Vendor::Webhook,
    ] {
        assert_eq!(vendor.most_button_id(), 255, "{vendor:?}");
    }
    let most = MOST_DISCORD_BUTTON_ID_CHARS;
    for chars in [most - 1, most] {
        let held = discord().held_buttons(&[acting(chars)]).unwrap();
        assert_eq!(held, [acting(chars)]);
    }
    let error = discord().held_buttons(&[acting(most + 1)]).unwrap_err();
    assert_eq!(error.reason(), Kind::BadButton);
    assert_eq!(error.vendor(), Some(Vendor::Discord));
    assert_eq!(error.sizes(), Some((most + 1, most)));
    // What Discord refuses, Slack and a Teams bot take, up to the longest
    // id there is.
    let bot = Target::teams_bot("https://smba.example", secret("t"), "19:abc").unwrap();
    for target in [slack(), bot] {
        for chars in [most + 1, MOST_BUTTON_ID_CHARS] {
            assert!(target.held_buttons(&[acting(chars)]).is_ok(), "{chars}");
        }
    }
    // A link is held to its own bound, and not to an id's.
    assert!(discord().held_buttons(&[linked(most + 1)]).is_ok());
}

#[test]
fn an_action_carries_a_json_object_and_a_link_none() {
    let button = Button::action("Go", "go", Style::Secondary)
        .unwrap()
        .value(r#"{"project":"widget"}"#)
        .unwrap();
    assert_eq!(button.carries(), Some(r#"{"project":"widget"}"#));
    let action = Button::action("Go", "go", Style::Secondary).unwrap();
    let long = format!(r#"{{"a":"{}"}}"#, "b".repeat(MOST_BUTTON_VALUE_CHARS));
    for value in ["widget", "[1]", "{", "", long.as_str()] {
        let error = action.clone().value(value).unwrap_err();
        assert_eq!(error.reason(), Kind::BadButton, "{value}");
    }
    let link = Button::link("Go", "https://example.org").unwrap();
    assert_eq!(link.value("{}").unwrap_err().reason(), Kind::BadButton);
}

#[test]
fn an_action_carries_any_text_to_slack_alone() {
    let action = Button::action("Go", "go", Style::Primary).unwrap();
    for value in [
        "widget",
        "{}",
        " ",
        &"\u{e9}".repeat(MOST_BUTTON_VALUE_CHARS),
    ] {
        let button = action.clone().plain_value(value).unwrap();
        assert_eq!(button.carries(), Some(value));
        assert_eq!(button.style(), Some(Style::Primary));
        let valued = [button];
        let block: serde_json::Value = serde_json::from_str(&slack_written(&valued)).unwrap();
        assert_eq!(block["elements"][0]["value"], value);
        assert_eq!(slack().held_buttons(&valued).unwrap(), valued);
        let teams = Target::teams_bot("https://smba.example", secret("t"), "19:abc").unwrap();
        for target in [discord(), teams] {
            let error = target.held_buttons(&valued).unwrap_err();
            assert_eq!(error.reason(), Kind::Unsupported, "{value}");
        }
    }
    // The object a value is written as is one Teams carries.
    let teams = Target::teams_bot("https://smba.example", secret("t"), "19:abc").unwrap();
    let object = action.clone().value("{}").unwrap();
    assert!(teams.held_buttons(&[object, linked(20)]).is_ok());
    for value in ["", &"a".repeat(MOST_BUTTON_VALUE_CHARS + 1)] {
        let error = action.clone().plain_value(value).unwrap_err();
        assert_eq!(error.reason(), Kind::BadButton);
    }
    let link = Button::link("Go", "https://example.org").unwrap();
    assert_eq!(
        link.plain_value("widget").unwrap_err().reason(),
        Kind::BadButton
    );
}

#[test]
fn every_style_is_named() {
    let names: Vec<&str> = Style::ALL.iter().map(|style| style.name()).collect();
    assert_eq!(names, ["primary", "secondary", "danger"]);
    assert_eq!(Style::default(), Style::Secondary);
}

#[test]
fn only_slack_discord_and_teams_show_buttons() {
    let shown: Vec<Vendor> = [
        Vendor::Slack,
        Vendor::Discord,
        Vendor::Teams,
        Vendor::Matrix,
        Vendor::Mastodon,
        Vendor::Ntfy,
        Vendor::Gotify,
        Vendor::Apprise,
        Vendor::Webhook,
    ]
    .into_iter()
    .filter(|vendor| vendor.shows_buttons())
    .collect();
    assert_eq!(shown, [Vendor::Slack, Vendor::Discord, Vendor::Teams]);
}

#[test]
fn an_action_without_a_label_is_shown_by_no_vendor_that_shows_labels() {
    let bare = Button::unlabelled("deploy").unwrap();
    assert_eq!((bare.label(), bare.id()), ("", Some("deploy")));
    assert_eq!(bare.style(), Some(Style::Secondary));
    for target in [slack(), discord()] {
        let error = target
            .held_buttons(std::slice::from_ref(&bare))
            .unwrap_err();
        assert_eq!(error.reason(), Kind::BadButton);
    }
    let most = "a".repeat(MOST_BUTTON_ID_CHARS);
    assert!(Button::unlabelled(&most).is_ok());
    for id in ["", "two words", "a\u{7}", &format!("{most}a")] {
        assert_eq!(
            Button::unlabelled(id).unwrap_err().reason(),
            Kind::BadButton,
            "{id:?}"
        );
    }
}

#[test]
fn buttons_are_held_to_what_the_target_shows() {
    let go = Button::action("Go", "go", Style::Primary).unwrap();
    let valued = go.clone().value("{}").unwrap();
    let link = Button::link("Read", "https://example.org").unwrap();
    assert_eq!(slack().held_buttons(&[]).unwrap(), []);
    assert_eq!(matrix().held_buttons(&[]).unwrap(), []);
    assert_eq!(
        slack()
            .held_buttons(&[go.clone(), link.clone()])
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        slack()
            .held_buttons(std::slice::from_ref(&valued))
            .unwrap()
            .len(),
        1
    );
    let refused = [
        (
            matrix().held_buttons(std::slice::from_ref(&link)),
            Kind::Unsupported,
        ),
        (discord().held_buttons(&[valued]), Kind::Unsupported),
        (
            Target::teams_webhook(secret("https://example.org/hook"))
                .unwrap()
                .held_buttons(std::slice::from_ref(&go)),
            Kind::Unsupported,
        ),
        (
            slack().held_buttons(&[go.clone(), go.clone()]),
            Kind::BadButton,
        ),
        (
            slack().held_buttons(&vec![link.clone(); MOST_BUTTONS + 1]),
            Kind::TooManyButtons,
        ),
    ];
    for (held, kind) in refused {
        assert_eq!(held.unwrap_err().reason(), kind);
    }
    let most = vec![link.clone(); MOST_BUTTONS];
    assert_eq!(slack().held_buttons(&most).unwrap().len(), MOST_BUTTONS);
    let hook = Target::teams_webhook(secret("https://example.org/hook")).unwrap();
    assert!(hook.held_buttons(&[link]).is_ok());
    let many = slack().held_buttons(&vec![go; 2]).unwrap_err();
    assert_eq!(many.reason(), Kind::BadButton);
}

#[test]
fn discord_rows_hold_five_buttons() {
    let buttons: Vec<Button> = (0..6)
        .map(|at| Button::action("Go", &format!("go{at}"), Style::Danger).unwrap())
        .chain([Button::link("Read", "https://example.org").unwrap()])
        .collect();
    let written = discord_written(&buttons);
    let rows: serde_json::Value = serde_json::from_str(&written).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["components"].as_array().unwrap().len(), 5);
    assert_eq!(rows[0]["components"][0]["style"], 4);
    assert_eq!(rows[1]["components"][1]["style"], 5);
    assert_eq!(rows[1]["components"][1]["url"], "https://example.org");
    assert!(super::discord(&[]).is_none());
}

fn discord_written(buttons: &[Button]) -> String {
    super::discord(buttons).unwrap().compact()
}

#[test]
fn a_teams_card_executing_an_action_is_of_version_1_5() {
    let link = Button::link("Read", "https://example.org").unwrap();
    let go = Button::action("Go", "go", Style::Primary)
        .unwrap()
        .value(r#"{"a":1}"#)
        .unwrap();
    let (actions, version) = teams(std::slice::from_ref(&link), "1.0");
    assert_eq!(version, "1.0");
    assert!(actions.is_some());
    let both = [link, go];
    let (actions, version) = teams(&both, "1.0");
    assert_eq!(version, EXECUTING_VERSION);
    let actions: serde_json::Value = serde_json::from_str(&actions.unwrap().compact()).unwrap();
    assert_eq!(actions[1]["verb"], "go");
    assert_eq!(actions[1]["data"]["a"], 1);
    assert_eq!(actions[1]["style"], "positive");
    let styled =
        [Style::Secondary, Style::Danger].map(|style| Button::action("Go", "go", style).unwrap());
    let (actions, _) = teams(&styled, "1.0");
    let actions: serde_json::Value = serde_json::from_str(&actions.unwrap().compact()).unwrap();
    assert_eq!(
        actions[0].get("style"),
        None,
        "the plain style is named by none"
    );
    assert_eq!(actions[1]["style"], "destructive");
    assert_eq!(teams(&[], "1.0"), (None, "1.0"));
}

#[test]
fn a_slack_button_names_its_value_and_its_style() {
    let buttons = [
        Button::action("Go", "go", Style::Secondary)
            .unwrap()
            .value(r#"{"a":1}"#)
            .unwrap(),
        Button::action("Stop", "stop", Style::Danger).unwrap(),
    ];
    let block: serde_json::Value = serde_json::from_str(&slack_written(&buttons)).unwrap();
    assert_eq!(block["type"], "actions");
    assert_eq!(block["elements"][0]["value"], r#"{"a":1}"#);
    assert!(block["elements"][0].get("style").is_none());
    assert_eq!(block["elements"][1]["style"], "danger");
    assert!(super::slack(&[]).is_none());
}

fn slack_written(buttons: &[Button]) -> String {
    super::slack(buttons).unwrap().compact()
}
