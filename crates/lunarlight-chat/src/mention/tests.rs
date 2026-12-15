use super::*;

const GUID: &str = "8d9c3a51-2c0f-4b6e-9a1e-0f3b2c4d5e6f";

#[test]
fn a_mention_holds_whom_it_names_and_the_name_it_is_shown_as() {
    let user = Mention::user("U0123ABCD");
    assert_eq!(
        (user.whom(), user.id(), user.name()),
        (Whom::User, "U0123ABCD", None)
    );
    assert_eq!(user.shown(), "U0123ABCD");
    let role = Mention::role("1").named("  Release\n team ");
    assert_eq!(
        (role.whom(), role.name()),
        (Whom::Role, Some("Release team"))
    );
    assert_eq!(role.shown(), "Release team");
}

#[test]
fn each_vendor_writes_a_mention_its_own_way() {
    let cases = [
        (Mention::user("U0123ABCD"), Vendor::Slack, "<@U0123ABCD>"),
        (Mention::user("W0123ABCD"), Vendor::Slack, "<@W0123ABCD>"),
        (
            Mention::role("S0123ABCD"),
            Vendor::Slack,
            "<!subteam^S0123ABCD>",
        ),
        (Mention::user("123"), Vendor::Discord, "<@123>"),
        (Mention::role("456"), Vendor::Discord, "<@&456>"),
        (
            Mention::user("@ann:example.org"),
            Vendor::Matrix,
            "@ann:example.org",
        ),
        (
            Mention::user(GUID).named("Ann Lee"),
            Vendor::Teams,
            "<at>Ann Lee</at>",
        ),
        (
            Mention::user(GUID),
            Vendor::Teams,
            &format!("<at>{GUID}</at>"),
        ),
    ];
    for (mention, vendor, written) in cases {
        assert!(mention.written_on(vendor), "{mention:?} {vendor:?}");
        assert_eq!(mention.written(vendor), written);
    }
    assert_eq!(
        Mention::user("@ann:example.org").pill(),
        "<a href=\"https://matrix.to/#/@ann:example.org\">@ann:example.org</a>"
    );
    assert_eq!(Mention::user("x").written(Vendor::Mastodon), "x");
}

#[test]
fn a_mention_not_of_its_vendor_s_shape_is_not_written() {
    let refused = [
        (Mention::user("S0123ABCD"), Vendor::Slack),
        (Mention::user("U1"), Vendor::Slack),
        (Mention::user("u0123abcd"), Vendor::Slack),
        (Mention::role("U0123ABCD"), Vendor::Slack),
        (Mention::user("<@everyone>"), Vendor::Discord),
        (Mention::role(&"9".repeat(21)), Vendor::Discord),
        (Mention::user("ann:example.org"), Vendor::Matrix),
        (Mention::user("@:example.org"), Vendor::Matrix),
        (Mention::user("@ann:"), Vendor::Matrix),
        (Mention::user("@a\"nn:example.org"), Vendor::Matrix),
        (
            Mention::user(&format!("@{}:x", "a".repeat(255))),
            Vendor::Matrix,
        ),
        (Mention::role("@ann:example.org"), Vendor::Matrix),
        (Mention::user("8d9c3a51-2c0f-4b6e-9a1e"), Vendor::Teams),
        (
            Mention::user("8d9c3a51-2c0f-4b6e-9a1e-0f3b2c4d5e6g"),
            Vendor::Teams,
        ),
        (Mention::user(GUID).named("**Ann**"), Vendor::Teams),
        (Mention::user(GUID).named(" "), Vendor::Teams),
        (
            Mention::user(GUID).named(&"a".repeat(MOST_MENTION_NAME_CHARS + 1)),
            Vendor::Teams,
        ),
        (Mention::role(GUID), Vendor::Teams),
        (Mention::user("@ann@mastodon.example"), Vendor::Mastodon),
    ];
    for (mention, vendor) in refused {
        assert!(!mention.written_on(vendor), "{mention:?} {vendor:?}");
        let error = held(std::slice::from_ref(&mention), vendor, MOST_MENTIONS).unwrap_err();
        assert_eq!(error.reason(), Kind::BadMention, "{mention:?}");
    }
    let named = Mention::user(GUID).named(&"a".repeat(MOST_MENTION_NAME_CHARS));
    assert!(named.written_on(Vendor::Teams));
}

#[test]
fn each_mention_is_held_once_and_no_more_than_a_message_takes() {
    let given = [
        Mention::user("1"),
        Mention::role("1"),
        Mention::user("1").named("again"),
        Mention::user("2"),
    ];
    let held = held(&given, Vendor::Discord, MOST_MENTIONS).unwrap();
    let ids: Vec<(Whom, &str)> = held
        .iter()
        .map(|mention| (mention.whom(), mention.id()))
        .collect();
    assert_eq!(
        ids,
        [(Whom::User, "1"), (Whom::Role, "1"), (Whom::User, "2")]
    );
    let many: Vec<Mention> = (1..=MOST_MENTIONS)
        .map(|id| Mention::user(&id.to_string()))
        .collect();
    assert_eq!(
        super::held(&many, Vendor::Discord, MOST_MENTIONS)
            .unwrap()
            .len(),
        MOST_MENTIONS
    );
    let more: Vec<Mention> = (1..=MOST_MENTIONS + 1)
        .map(|id| Mention::user(&id.to_string()))
        .collect();
    let error = super::held(&more, Vendor::Discord, MOST_MENTIONS).unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyMentions);
    assert_eq!(error.sizes(), Some((MOST_MENTIONS + 1, MOST_MENTIONS)));
    assert_eq!(
        error.to_string(),
        "Discord: the post names more mentions than a message takes: it is 101 mentions, and may be 100"
    );
}
