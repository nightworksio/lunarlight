use super::*;

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

#[test]
fn a_webhook_is_an_https_url_or_plain_http_to_this_machine() {
    for url in [
        "https://hooks.slack.com/services/T0/B0/x",
        "https://discord.com/api/webhooks/1/abc?thread_id=2",
        "http://localhost:8080/hook",
        "http://127.0.0.1/hook",
    ] {
        for made in [
            Target::slack_webhook(secret(url)),
            Target::discord_webhook(secret(url)),
            Target::teams_webhook(secret(url)),
        ] {
            let target = made.unwrap();
            assert!(target.is_webhook());
        }
    }
    for url in [
        "http://hooks.example/x",
        "https://user:pass@hooks.example/x",
        "https://hooks.example/x#y",
        "hooks.example/x",
        "https://hooks.example/a b",
    ] {
        let error = Target::slack_webhook(secret(url)).unwrap_err();
        assert_eq!(error.reason(), Kind::BadUrl, "{url}");
        assert_eq!(error.vendor(), Some(Vendor::Slack));
    }
}

#[test]
fn no_debug_of_a_target_shows_its_credential() {
    let targets = [
        Target::slack_webhook(secret("https://hooks.slack.com/services/T0/B0/hidden")).unwrap(),
        Target::slack(secret("xoxb-hidden"), "C0123").unwrap(),
        Target::discord(secret("hidden.bot.token"), "1566184281406177531").unwrap(),
        Target::matrix(
            "https://matrix.example",
            secret("syt_hidden"),
            "!room:matrix.example",
        )
        .unwrap(),
        Target::mastodon(
            "https://mastodon.example",
            secret("hidden"),
            Statuses::new(),
        )
        .unwrap(),
    ];
    for target in targets {
        let shown = format!("{target:?}");
        assert!(!shown.contains("hidden"), "{shown}");
    }
}

#[test]
fn a_channel_and_a_room_are_written_as_their_vendor_writes_them() {
    assert!(Target::slack(secret("t"), "C0123ABC").is_ok());
    assert!(Target::slack(secret("t"), "#general").is_ok());
    assert!(Target::discord(secret("t"), "1").is_ok());
    assert!(Target::discord(secret("t"), &"9".repeat(20)).is_ok());
    assert!(Target::matrix("https://m.example", secret("t"), "!a:m.example").is_ok());
    assert!(Target::slack(secret("t"), &"C".repeat(MOST_PLACE_BYTES)).is_ok());
    let refused = [
        Target::slack(secret("t"), ""),
        Target::slack(secret("t"), "C 1"),
        Target::slack(secret("t"), "."),
        Target::slack(secret("t"), ".."),
        Target::slack(secret("t"), &"C".repeat(MOST_PLACE_BYTES + 1)),
        Target::discord(secret("t"), ""),
        Target::discord(secret("t"), "12a"),
        Target::discord(secret("t"), &"9".repeat(21)),
        Target::matrix("https://m.example", secret("t"), "#alias:m.example"),
        Target::matrix("https://m.example", secret("t"), "!"),
        Target::matrix("https://m.example", secret("t"), "!a b:m.example"),
    ];
    for made in refused {
        assert_eq!(made.unwrap_err().reason(), Kind::BadPlace);
    }
}

#[test]
fn a_token_a_header_cannot_carry_as_it_is_is_refused_when_it_is_given() {
    for token in ["t\n", "t\r\nX-Other: 1", " t", "t ", "", "t\u{f6}"] {
        let made = [
            (Target::slack(secret(token), "C0123ABC"), Vendor::Slack),
            (Target::discord(secret(token), "1"), Vendor::Discord),
            (
                Target::matrix("https://m.example", secret(token), "!a:m.example"),
                Vendor::Matrix,
            ),
            (
                Target::mastodon("https://m.example", secret(token), Statuses::new()),
                Vendor::Mastodon,
            ),
        ];
        for (made, vendor) in made {
            let refused = made.unwrap_err();
            assert_eq!(
                (refused.reason(), refused.vendor()),
                (Kind::BadToken, Some(vendor)),
                "{token:?}"
            );
        }
    }
    // A place or a base that is wrong is the caller's own text and no
    // secret, so it is refused first.
    assert_eq!(
        Target::slack(secret("t\n"), "").unwrap_err().reason(),
        Kind::BadPlace
    );
    assert_eq!(
        Target::mastodon("m.example", secret("t\n"), Statuses::new())
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
}

#[test]
fn a_base_is_a_url_others_are_below_with_no_slash_at_its_end() {
    let matrix = Target::matrix("https://matrix.example/", secret("t"), "!a:b").unwrap();
    assert_eq!(
        matrix.way,
        Way::Api {
            base: "https://matrix.example".to_owned(),
            token: Some(Credential::new(secret("t")).unwrap()),
            place: "!a:b".to_owned(),
        }
    );
    for base in [
        "http://matrix.example",
        "https://matrix.example?x=1",
        "matrix.example",
    ] {
        assert_eq!(
            Target::matrix(base, secret("t"), "!a:b")
                .unwrap_err()
                .reason(),
            Kind::BadUrl
        );
        assert_eq!(
            Target::mastodon(base, secret("t"), Statuses::new())
                .unwrap_err()
                .reason(),
            Kind::BadUrl
        );
    }
}

#[test]
fn an_api_is_moved_to_another_base_and_a_webhook_is_not() {
    let slack = Target::slack(secret("t"), "C1")
        .unwrap()
        .at("http://127.0.0.1:9/api/")
        .unwrap();
    assert!(matches!(&slack.way, Way::Api { base, .. } if base == "http://127.0.0.1:9/api"));
    let mastodon = Target::mastodon("https://a.example", secret("t"), Statuses::new())
        .unwrap()
        .at("https://b.example")
        .unwrap();
    assert!(matches!(&mastodon.way, Way::Server { base, .. } if base == "https://b.example"));
    assert_eq!(
        Target::slack(secret("t"), "C1")
            .unwrap()
            .at("ftp://x")
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
    let webhook = Target::teams_webhook(secret("https://h.example/x")).unwrap();
    assert_eq!(
        webhook.at("https://other.example").unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_discord_bot_names_itself_unless_the_caller_names_another() {
    let bot = Target::discord(secret("t"), "1").unwrap();
    assert_eq!(
        bot.agent(),
        Some(concat!(
            "DiscordBot (https://github.com/nightworksio/lunarlight, ",
            env!("CARGO_PKG_VERSION"),
            ")"
        ))
    );
    assert_eq!(bot.identified("Mine/1").agent(), Some("Mine/1"));
    let hook = Target::discord_webhook(secret("https://h.example/x")).unwrap();
    assert_eq!(hook.agent(), None);
    assert_eq!(hook.identified("Mine/1").agent(), Some("Mine/1"));
}

#[test]
fn a_target_answers_what_it_is() {
    let limits = Limits::new().parts(2);
    let target = Target::teams_webhook(secret("https://h.example/x"))
        .unwrap()
        .limits(limits);
    assert_eq!(target.vendor(), Vendor::Teams);
    assert_eq!(target.held_to(), limits);
    assert!(!Target::slack(secret("t"), "C").unwrap().is_webhook());
}

#[test]
fn a_status_is_written_as_the_caller_says() {
    let statuses = Statuses::default();
    assert_eq!(statuses.seen_by(), Visibility::Public);
    assert_eq!(statuses.language_code(), None);
    assert_eq!(statuses.content_warning(), None);
    assert_eq!(statuses.url_length(), crate::MASTODON_URL_LENGTH);
    let statuses = statuses
        .visibility(Visibility::Private)
        .language("zh-TW")
        .unwrap()
        .warning("  spoilers\nahead ")
        .counting_urls_as(30);
    assert_eq!(statuses.seen_by().name(), "private");
    assert_eq!(statuses.language_code(), Some("zh-TW"));
    assert_eq!(statuses.content_warning(), Some("spoilers ahead"));
    assert_eq!(statuses.url_length(), 30);
    assert_eq!(Statuses::new().warning(" \n").content_warning(), None);
    for code in crate::MASTODON_LANGUAGES {
        let statuses = Statuses::new().language(code).unwrap();
        assert_eq!(statuses.language_code(), Some(code));
    }
    for code in [
        "e", "engl", "EN", "e1", "", "nld", "zh-tw", "zh_TW", "en-GB",
    ] {
        assert_eq!(
            Statuses::new().language(code).unwrap_err().reason(),
            Kind::BadLanguage,
            "{code}"
        );
    }
    let names: Vec<&str> = [
        Visibility::Public,
        Visibility::Unlisted,
        Visibility::Private,
    ]
    .iter()
    .map(|visibility| visibility.name())
    .collect();
    assert_eq!(names, ["public", "unlisted", "private"]);
}

#[test]
fn a_language_mastodon_does_not_list_is_taken_by_name_as_it_is_written() {
    let longest = format!("nl-x-{}", ["abcdefgh"; 13].join("-"));
    let longest = format!("{longest}-abcdef");
    assert_eq!(longest.len(), lunarlight_locale::Tag::MOST_BYTES);
    for code in ["nld", "zh-hant-TW", "en-GB", "tok", "x-ours", &longest] {
        let statuses = Statuses::new().language_unlisted(code).unwrap();
        assert_eq!(statuses.language_code(), Some(code));
    }
    let longer = format!("{longest}g");
    for code in ["", "e", "zh_TW", "nl--be", "nl\n", "nl-", &longer] {
        let refused = Statuses::new().language_unlisted(code).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadLanguage, "{code}");
    }
}

#[test]
fn an_ntfy_topic_is_named_as_ntfy_names_one_and_its_token_is_optional() {
    for topic in ["a", "alerts_2-x", &"t".repeat(MOST_NTFY_TOPIC_BYTES)] {
        let target = Target::ntfy("https://ntfy.sh", secret(topic), None).unwrap();
        assert_eq!(target.vendor(), Vendor::Ntfy);
        assert!(!target.is_webhook());
    }
    for topic in [
        "",
        "a b",
        "a/b",
        "ä",
        &"t".repeat(MOST_NTFY_TOPIC_BYTES + 1),
    ] {
        assert_eq!(
            Target::ntfy("https://ntfy.sh", secret(topic), None)
                .unwrap_err()
                .reason(),
            Kind::BadPlace,
            "{topic}"
        );
    }
    assert_eq!(
        Target::ntfy("ftp://ntfy.sh", secret("a"), None)
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
    assert_eq!(
        Target::ntfy("https://ntfy.sh", secret("a"), Some(secret("tk_a b ")))
            .unwrap_err()
            .reason(),
        Kind::BadToken
    );
    let shown = format!(
        "{:?}",
        Target::ntfy(
            "https://ntfy.sh",
            secret("hidden"),
            Some(secret("tk_hidden"))
        )
        .unwrap()
    );
    assert!(!shown.contains("hidden"), "{shown}");
}

#[test]
fn a_gotify_server_is_a_base_and_its_token_one_a_header_carries() {
    let target = Target::gotify("https://push.example/gotify/", secret("AbC.d")).unwrap();
    assert_eq!(target.vendor(), Vendor::Gotify);
    assert!(!format!("{target:?}").contains("AbC"));
    assert_eq!(
        Target::gotify("push.example", secret("a"))
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
    assert_eq!(
        Target::gotify("https://push.example", secret(""))
            .unwrap_err()
            .reason(),
        Kind::BadToken
    );
}

#[test]
fn a_priority_is_one_the_vendor_takes() {
    let ntfy = || Target::ntfy("https://ntfy.sh", secret("a"), None).unwrap();
    let gotify = || Target::gotify("https://g.example", secret("a")).unwrap();
    assert_eq!(ntfy().notice_priority(), None);
    for level in [1, 3, 5] {
        assert_eq!(
            ntfy().priority(level).unwrap().notice_priority(),
            Some(level)
        );
    }
    for level in [0, 10] {
        assert_eq!(
            gotify().priority(level).unwrap().notice_priority(),
            Some(level)
        );
    }
    for refused in [
        ntfy().priority(0),
        ntfy().priority(6),
        gotify().priority(11),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::BadPriority);
    }
    let slack = Target::slack(secret("t"), "C1").unwrap();
    assert_eq!(slack.priority(1).unwrap_err().reason(), Kind::Unsupported);
}

#[test]
fn an_ntfy_or_gotify_target_takes_another_base() {
    let ntfy = Target::ntfy("https://ntfy.sh", secret("a"), None)
        .unwrap()
        .at("http://localhost:2586/")
        .unwrap();
    let thread = ntfy.cut(&crate::Post::new("t", "x").unwrap()).unwrap();
    assert_eq!(
        ntfy.request(&thread, 0, &[]).unwrap().url.expose().as_str(),
        "http://localhost:2586/"
    );
    let gotify = Target::gotify("https://g.example", secret("a"))
        .unwrap()
        .at("http://localhost:8080")
        .unwrap();
    let thread = gotify.cut(&crate::Post::new("t", "x").unwrap()).unwrap();
    assert_eq!(
        gotify
            .request(&thread, 0, &[])
            .unwrap()
            .url
            .expose()
            .as_str(),
        "http://localhost:8080/message"
    );
}

#[test]
fn a_teams_bot_names_its_service_and_its_conversation() {
    let target = Target::teams_bot(
        "https://smba.trafficmanager.net/emea/",
        secret("t"),
        "a:1x-Y_z",
    )
    .unwrap();
    assert_eq!(target.vendor(), Vendor::Teams);
    assert!(!target.is_webhook());
    // A conversation is a segment of each request's path, where a dot or
    // two alone is a step and three are a name.
    assert!(Target::teams_bot("https://smba.example", secret("t"), "...").is_ok());
    assert!(Target::teams_bot("https://smba.example", secret("t"), ".a").is_ok());
    for conversation in ["", "a b", "é", ".", "..", &"c".repeat(MOST_PLACE_BYTES + 1)] {
        assert_eq!(
            Target::teams_bot("https://smba.example", secret("t"), conversation)
                .unwrap_err()
                .reason(),
            Kind::BadPlace,
            "{conversation}"
        );
    }
    assert_eq!(
        Target::teams_bot("smba.example", secret("t"), "a")
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
    assert_eq!(
        Target::teams_bot("https://smba.example", secret("t\n"), "a")
            .unwrap_err()
            .reason(),
        Kind::BadToken
    );
}

#[test]
fn a_teams_bot_not_signed_in_is_a_target_all_the_same() {
    let service = "https://smba.trafficmanager.net/emea/";
    let unsigned = Target::teams_bot_unsigned(service, "a:1x-Y_z").unwrap();
    assert_eq!(unsigned.vendor(), Vendor::Teams);
    assert!(!unsigned.is_webhook());
    assert!(!unsigned.is_signed());
    assert_eq!(
        unsigned.way,
        Way::Api {
            base: "https://smba.trafficmanager.net/emea".to_owned(),
            token: None,
            place: "a:1x-Y_z".to_owned(),
        }
    );
    // It is held to a bot's message, as a signed one is.
    assert_eq!(unsigned.most_message(), Some(crate::MOST_TEAMS_BOT_BYTES));
    for conversation in ["", "a b", ".", ".."] {
        let refused = Target::teams_bot_unsigned(service, conversation).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.vendor()),
            (Kind::BadPlace, Some(Vendor::Teams)),
            "{conversation}"
        );
    }
    assert_eq!(
        Target::teams_bot_unsigned("smba.example", "a")
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
    // Signed, it is the target its token makes, with all it was told.
    let limits = Limits::new().parts(3);
    let signed = unsigned.clone().limits(limits).signed(secret("t")).unwrap();
    assert!(signed.is_signed());
    let made = Target::teams_bot(service, secret("t"), "a:1x-Y_z").unwrap();
    assert_eq!(signed, made.limits(limits));
    let refused = unsigned.signed(secret("t\n")).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.vendor()),
        (Kind::BadToken, Some(Vendor::Teams))
    );
}

#[test]
fn a_target_is_signed_anew_with_another_token_and_a_webhook_with_none() {
    let hook = Target::slack_webhook(secret("https://hooks.slack.com/services/T0/B0/x")).unwrap();
    let slack = Target::slack(secret("old"), "C0123ABC").unwrap().single();
    let mastodon = |token: &str| {
        Target::mastodon("https://m.example", secret(token), Statuses::new()).unwrap()
    };
    let gotify = |token: &str| Target::gotify("https://g.example", secret(token)).unwrap();
    let ntfy = |token: Option<&str>| {
        Target::ntfy("https://ntfy.example", secret("topic"), token.map(secret)).unwrap()
    };
    // Every target but a bot that is not signed in carries its credential.
    for target in [
        hook.clone(),
        slack.clone(),
        mastodon("old"),
        gotify("old"),
        ntfy(None),
        ntfy(Some("old")),
    ] {
        assert!(target.is_signed(), "{target:?}");
    }
    // An API's token, a server's and a topic's are each replaced, and a
    // topic no token guarded is given one.
    let made = Target::slack(secret("new"), "C0123ABC").unwrap().single();
    assert_eq!(slack.clone().signed(secret("new")).unwrap(), made);
    assert_eq!(
        mastodon("old").signed(secret("new")).unwrap(),
        mastodon("new")
    );
    assert_eq!(gotify("old").signed(secret("new")).unwrap(), gotify("new"));
    for before in [None, Some("old")] {
        let signed = ntfy(before).signed(secret("new")).unwrap();
        assert_eq!(signed, ntfy(Some("new")));
    }
    // A token no header carries is refused, by the vendor it was for.
    for target in [slack, mastodon("old"), gotify("old"), ntfy(None)] {
        let vendor = target.vendor();
        let refused = target.signed(secret("t\n")).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.vendor()),
            (Kind::BadToken, Some(vendor))
        );
    }
    // A webhook's URL is its credential: it takes no token, good or not.
    for token in ["new", "t\n"] {
        let refused = hook.clone().signed(secret(token)).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.vendor()),
            (Kind::Unsupported, Some(Vendor::Slack)),
            "{token:?}"
        );
    }
}

#[test]
fn a_teams_webhook_not_addressed_cuts_a_post_and_writes_no_request() {
    let url = "https://example.webhook.office.com/workflows/abc";
    let unaddressed = Target::teams_webhook_unaddressed();
    let hook = Target::teams_webhook(secret(url)).unwrap();
    assert_eq!(unaddressed.vendor(), Vendor::Teams);
    assert!(unaddressed.is_webhook());
    assert!(unaddressed.is_signed());
    assert!(!unaddressed.is_addressed());
    assert!(hook.is_addressed());
    // It cuts a post as the webhook does, held to the same message.
    let post = crate::Post::new("t", "words").unwrap();
    let thread = unaddressed.cut(&post).unwrap();
    assert_eq!(thread, hook.cut(&post).unwrap());
    assert_eq!(unaddressed.most_message(), hook.most_message());
    let refused = unaddressed.request(&thread, 0, &[]).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.vendor()),
        (Kind::BadUrl, Some(Vendor::Teams))
    );
    // Addressed, it is the webhook, with all it was told.
    let limits = Limits::new().parts(3);
    let addressed = unaddressed
        .clone()
        .limits(limits)
        .single()
        .addressed(secret(url))
        .unwrap();
    assert_eq!(addressed, hook.clone().limits(limits).single());
    assert_eq!(
        addressed.request(&thread, 0, &[]).unwrap(),
        hook.request(&thread, 0, &[]).unwrap()
    );
    for url in ["http://example.org/hook", "example.org"] {
        let refused = unaddressed.clone().addressed(secret(url)).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadUrl, "{url}");
    }
    // A webhook its chat issued anew takes the place of the one it was.
    let other = "https://example.webhook.office.com/workflows/def";
    assert_eq!(
        hook.addressed(secret(other)).unwrap(),
        Target::teams_webhook(secret(other)).unwrap()
    );
    // What is reached by a token has no URL of its own to be given.
    let slack = Target::slack(secret("t"), "C0123ABC").unwrap();
    assert!(slack.is_addressed());
    assert_eq!(
        slack.addressed(secret(url)).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_slack_webhook_not_addressed_cuts_a_post_and_writes_no_request() {
    let url = "https://hooks.slack.com/services/T0/B0/abc";
    let unaddressed = Target::slack_webhook_unaddressed();
    let hook = Target::slack_webhook(secret(url)).unwrap();
    assert_eq!(unaddressed.vendor(), Vendor::Slack);
    assert!(unaddressed.is_webhook());
    assert!(!unaddressed.is_addressed());
    let post = crate::Post::new("t", "words").unwrap();
    let thread = unaddressed.cut(&post).unwrap();
    assert_eq!(thread, hook.cut(&post).unwrap());
    let refused = unaddressed.request(&thread, 0, &[]).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.vendor()),
        (Kind::BadUrl, Some(Vendor::Slack))
    );
    assert_eq!(unaddressed.addressed(secret(url)).unwrap(), hook);
}

#[test]
fn a_discord_forum_is_addressed_to_no_thread() {
    let threaded = "https://discord.com/api/webhooks/1/x?thread_id=2";
    let plain = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    // A webhook that opens no thread of its own may post into one.
    assert_eq!(
        plain.clone().addressed(secret(threaded)).unwrap(),
        Target::discord_webhook(secret(threaded)).unwrap()
    );
    let forum = plain.forum().unwrap();
    assert_eq!(
        forum
            .clone()
            .addressed(secret(threaded))
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
    let other = "https://discord.com/api/webhooks/2/y";
    let made = Target::discord_webhook(secret(other)).unwrap();
    assert_eq!(
        forum.addressed(secret(other)).unwrap(),
        made.forum().unwrap()
    );
}

/// A Slack channel by a bot's token, in the workspace `T0123ABCD`.
fn in_team() -> Target {
    Target::slack(secret("xoxb-hidden"), "C0123")
        .unwrap()
        .in_team("T0123ABCD")
        .unwrap()
}

#[test]
fn a_slack_app_installed_across_an_organization_names_its_workspace() {
    assert_eq!(in_team().team(), Some("T0123ABCD"));
    assert_eq!(
        Target::slack(secret("xoxb-hidden"), "C0123")
            .unwrap()
            .team(),
        None
    );
    let most = format!("T{}", "A".repeat(MOST_PLACE_BYTES - 1));
    for team in ["TAB", "T0123ABCD", most.as_str()] {
        let target = Target::slack(secret("xoxb-hidden"), "C0123")
            .unwrap()
            .in_team(team)
            .unwrap();
        assert_eq!(target.team(), Some(team));
    }
    let longer = format!("T{}", "A".repeat(MOST_PLACE_BYTES));
    for team in [
        "",
        "T",
        "T1",
        "E0123ABCD",
        "t0123abcd",
        "T0123 ABCD",
        "T0123&x=1",
        longer.as_str(),
    ] {
        let refused = Target::slack(secret("xoxb-hidden"), "C0123")
            .unwrap()
            .in_team(team)
            .unwrap_err();
        assert_eq!(refused.reason(), Kind::BadPlace, "{team}");
    }
}

#[test]
fn a_team_is_named_on_slack_s_web_api_alone() {
    for target in [
        Target::slack_webhook(secret("https://hooks.slack.com/services/T0/B0/x")).unwrap(),
        Target::discord(secret("hidden"), "222").unwrap(),
        Target::matrix("https://m.example", secret("hidden"), "!room:m.example").unwrap(),
    ] {
        assert_eq!(
            target.in_team("T0123ABCD").unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn every_web_api_call_in_a_team_names_its_workspace() {
    use crate::{Account, Act, Post, Posted};

    let target = in_team();
    let post = Post::new("Release 2", "Now ready").unwrap();
    let thread = target.cut(&post).unwrap();
    let message = Posted::kept(Vendor::Slack, "1512085950.000216").unwrap();
    let body =
        |request: lunarlight_http::Request| -> String { String::from_utf8(request.body).unwrap() };
    let posted = body(target.request(&thread, 0, &[]).unwrap());
    assert!(
        posted.starts_with(r#"{"channel":"C0123","team_id":"T0123ABCD","text":"#),
        "{posted}"
    );
    let edited = body(target.edit(&thread, 0, &message).unwrap());
    assert!(
        edited.starts_with(r#"{"channel":"C0123","team_id":"T0123ABCD","ts":"1512085950.000216","#),
        "{edited}"
    );
    assert_eq!(
        body(target.delete(&message).unwrap()),
        r#"{"channel":"C0123","team_id":"T0123ABCD","ts":"1512085950.000216"}"#
    );
    for act in [Act::Pin, Act::Unpin] {
        let request = if act == Act::Pin {
            target.pin(&message)
        } else {
            target.unpin(&message)
        };
        assert_eq!(
            body(request.unwrap()),
            r#"{"channel":"C0123","team_id":"T0123ABCD","timestamp":"1512085950.000216"}"#
        );
    }
    assert_eq!(
        target.whoami().unwrap().url.expose().as_str(),
        "https://slack.com/api/auth.test?team_id=T0123ABCD"
    );
    let account = Account::kept(Vendor::Slack, "B0123ABCD").unwrap();
    assert_eq!(
        target
            .history(&account, None)
            .unwrap()
            .url
            .expose()
            .as_str(),
        "https://slack.com/api/conversations.history?channel=C0123&limit=100&include_all_metadata=true&team_id=T0123ABCD"
    );
}

#[test]
fn a_forum_is_discord_s_alone_and_never_a_webhook_s_thread() {
    let bot = Target::discord_forum(secret("t"), "222").unwrap();
    assert!(bot.is_forum());
    assert!(!Target::discord(secret("t"), "222").unwrap().is_forum());
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x?wait=false"))
        .unwrap()
        .forum()
        .unwrap();
    assert!(hook.is_forum() && hook.is_webhook());
    for refused in [
        Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x?thread_id=2"))
            .unwrap()
            .forum(),
        Target::discord_webhook(secret(
            "https://discord.com/api/webhooks/1/x?a=1&thread_id=2",
        ))
        .unwrap()
        .forum(),
        Target::slack(secret("t"), "C0123").unwrap().forum(),
        Target::slack_webhook(secret("https://hooks.slack.com/services/T/B/x"))
            .unwrap()
            .forum(),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
    assert_eq!(
        Target::discord_forum(secret("t"), "x")
            .unwrap_err()
            .reason(),
        Kind::BadPlace
    );
}

#[test]
fn a_thread_is_archived_after_what_a_discord_bot_says() {
    let minutes: Vec<u32> = ArchiveAfter::ALL
        .iter()
        .map(|after| after.minutes())
        .collect();
    assert_eq!(minutes, [60, 1_440, 4_320, 10_080]);
    let names: Vec<&str> = ArchiveAfter::ALL.iter().map(|after| after.name()).collect();
    assert_eq!(names, ["hour", "day", "three_days", "week"]);
    let bot = Target::discord(secret("t"), "222").unwrap();
    assert_eq!(bot.archived_after(), None);
    let bot = bot.archive_after(ArchiveAfter::Week).unwrap();
    assert_eq!(bot.archived_after(), Some(ArchiveAfter::Week));
    for refused in [
        Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x"))
            .unwrap()
            .archive_after(ArchiveAfter::Hour),
        Target::slack(secret("t"), "C0123")
            .unwrap()
            .archive_after(ArchiveAfter::Hour),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
}

#[test]
fn a_teams_bot_alone_is_threaded() {
    let bot = |conversation: &str| {
        Target::teams_bot(
            "https://smba.trafficmanager.net/teams/",
            secret("t"),
            conversation,
        )
        .unwrap()
    };
    let channel = bot("19:abc@thread.tacv2");
    assert!(!channel.is_threaded());
    assert!(channel.threaded().unwrap().is_threaded());
    let webhook = Target::teams_webhook(secret("https://h.example/x")).unwrap();
    for target in [
        crate::testing::slack(),
        bot("19:abc@thread.tacv2;messageid=1"),
        webhook,
    ] {
        assert_eq!(target.threaded().unwrap_err().reason(), Kind::Unsupported);
    }
}
