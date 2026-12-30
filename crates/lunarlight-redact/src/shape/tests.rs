use std::collections::BTreeSet;
use std::iter::Peekable;
use std::str::Chars;

use lunarlight_secret::withheld::KEY_PREFIXES;
use regex_automata::nfa::thompson::{NFA, State};
use regex_automata::util::{look::Look, primitives::StateID, syntax};

use super::*;
use crate::testing::{joined, pairs};

fn found(shape: &Shape, text: &str) -> Vec<String> {
    shape
        .found(text.as_bytes())
        .map(|range| text[range].to_owned())
        .collect()
}

fn standard(name: &str) -> Shape {
    Shape::standard()
        .unwrap()
        .into_iter()
        .find(|shape| shape.name() == name)
        .unwrap()
}

#[test]
fn the_first_group_is_what_is_removed() {
    let shape = Shape::new("pin", "pin=([0-9]+)").unwrap();
    assert_eq!(found(&shape, "pin=12 pin= pin=345"), ["12", "345"]);
}

#[test]
fn without_a_group_the_whole_match_is() {
    let shape = Shape::new("pin", "pin=[0-9]+").unwrap();
    assert_eq!(found(&shape, "a pin=12"), ["pin=12"]);
}

#[test]
fn a_group_that_took_no_part_leaves_the_whole_match() {
    let shape = Shape::new("pin", "pin=([0-9]+)|secret").unwrap();
    assert_eq!(found(&shape, "a secret pin=1"), ["secret", "1"]);
}

#[test]
fn nothing_is_not_something_to_remove() {
    let shape = Shape::new("none", "x*").unwrap();
    assert_eq!(found(&shape, "abxxc"), ["xx"]);
}

#[test]
fn a_proof_decides_by_what_would_be_removed() {
    let shape = Shape::new("id", "id [0-9a-z]+")
        .unwrap()
        .proven_by("[0-9]")
        .unwrap();
    assert_eq!(found(&shape, "id card id a1 id"), ["id a1"]);
}

#[test]
fn a_pattern_that_cannot_be_read_is_refused_by_name() {
    let refused = [
        Shape::new("ours", "(").unwrap_err(),
        Shape::new("ours", "a").unwrap().proven_by("[").unwrap_err(),
    ];
    for error in refused {
        assert!(
            matches!(&error, RuleError::Pattern { name, reason } if name == "ours" && reason.contains("unclosed")),
            "{error}"
        );
    }
}

#[test]
fn a_pattern_means_what_it_means_to_every_engine() {
    let found_by = |pattern: &str, text: &str| found(&Shape::new("x", pattern).unwrap(), text);
    assert_eq!(found_by(r"\<\w+\>", "a <b> c"), ["<b>"]);
    assert_eq!(found_by("é+", "aééa"), ["éé"]);
    assert_eq!(found_by(r"\v", "\n\x0b\x0c\r"), ["\x0b"]);
    assert_eq!(found_by(r"[!--]+", "a!,-.b"), ["!,-"]);
    assert_eq!(found_by(r"x(a)(b)", "xab"), ["a"]);
}

#[test]
fn a_pattern_other_engines_read_otherwise_is_refused() {
    for pattern in ["(?i)a", r"\b", "a**", "(?:a{900}){3}"] {
        assert!(
            matches!(Shape::new("ours", pattern), Err(RuleError::Pattern { .. })),
            "{pattern}"
        );
    }
}

#[test]
fn a_pattern_of_its_own_that_cannot_be_compiled_is_refused() {
    let refused = compiled("ours", "(").unwrap_err();
    assert!(
        matches!(&refused, RuleError::Pattern { name, .. } if name == "ours"),
        "{refused}"
    );
}

#[test]
fn what_is_random_is_told_from_what_is_a_word() {
    let scheme = standard("scheme");
    for word in [
        "Basic subscription",
        "Basic JavaScript",
        "bearer certificates",
        "Basic 2026-2027",
        "Basic a1b2c3d",
    ] {
        assert!(found(&scheme, word).is_empty(), "{word}");
    }
    for value in ["a1b2c3d4", "dXNlcjpwYXNz", "abcdefg1", "1abcdefg"] {
        assert_eq!(found(&scheme, &format!("bearer {value}")), [value]);
    }
}

#[test]
fn a_login_goes_up_to_the_last_at_sign_of_the_authority() {
    let login = standard("login");
    let cases = [
        ("db://app:pa@ss@host/x@y", vec!["app:pa@ss"]),
        ("db://:pass@host", vec![":pass"]),
        ("http://host:8080/me@x", vec![]),
        ("http://host:8080?me@x", vec![]),
        ("http://host:8080#me@x", vec![]),
        ("ssh://git@host:22/x", vec![]),
        (r#"["http://host:80","me@x"]"#, vec![]),
    ];
    for (text, logins) in cases {
        assert_eq!(found(&login, text), logins, "{text}");
    }
}

/// An encrypted JWT is taken whole, its five parts, with its encrypted key
/// empty where the key was agreed beforehand; an empty part elsewhere, or a
/// part too few, is no token.
#[test]
fn an_encrypted_jwt_is_taken_by_its_five_parts() {
    let jwt = standard("jwt");
    let header = joined("ey<>JhbGciOiJkaXIiLCJlbmMiOiJBMjU2R0NNIn0");
    let direct = format!("{header}..aXYtb2YtdHdlbHZl.Y2lwaGVy.dGFn");
    let wrapped = format!("{header}.ZW5jcnlwdGVkLWtleQ.aXYtb2YtdHdlbHZl.Y2lwaGVy.dGFn");
    assert_eq!(found(&jwt, &format!("refused {direct}.")), [direct]);
    assert_eq!(found(&jwt, &format!("\"{wrapped}\"")), [wrapped]);
    for near in [
        format!("{header}..aXYtb2YtdHdlbHZl.Y2lwaGVy"),
        format!("{header}.a2V5..Y2lwaGVy.dGFn"),
        format!("{header}..aXY.Y2lwaGVy."),
    ] {
        assert_eq!(found(&jwt, &near), Vec::<String>::new(), "{near}");
    }
}

#[test]
fn a_shape_stops_where_its_value_does() {
    let aws = standard("aws");
    let id = joined("AK<>IAABCDEFGHIJKLMNO2");
    assert_eq!(found(&aws, &format!("id={id};")), [id]);
    assert_eq!(
        found(&aws, "SLOVAKIAHANDELSMAATSCHAPPIJ 2"),
        Vec::<String>::new()
    );
}

/// A body of `length` characters for a made-up token, of the letters and
/// digits a random one has.
fn body(length: usize) -> String {
    "n0tAr3alK3yF0rAny".chars().cycle().take(length).collect()
}

fn none() -> Vec<String> {
    Vec::new()
}

#[test]
fn a_vendors_key_is_taken_by_its_prefix_and_its_length() {
    let keys = [
        ("anthropic", joined("sk-<>ant-api03-") + &body(93) + "AA"),
        ("anthropic", joined("sk-<>ant-admin01-") + &body(93) + "AA"),
        ("anthropic", joined("sk-<>ant-oat01-") + &body(93) + "AA"),
        ("openai", joined("sk-<>proj-") + &body(156)),
        ("openai", joined("sk-<>admin-") + &body(60)),
        ("openai", joined("sk-<>svcacct-") + &body(156)),
        (
            "openai",
            joined("sk-<>") + &body(20) + "T3BlbkFJ" + &body(20),
        ),
        ("linear", joined("lin_<>api_") + &body(40)),
        ("linear", joined("lin_<>oauth_") + &body(64)),
        ("npm", joined("npm_<>") + &body(36)),
        (
            "shopify",
            joined("shp<>at_") + &"0123456789abcdef".repeat(2),
        ),
        (
            "shopify",
            joined("shp<>rt_") + &"0123456789abcdef".repeat(2),
        ),
        (
            "shopify",
            joined("shp<>ss_") + &"0123456789abcdef".repeat(2),
        ),
        ("sendgrid", joined("S<>G.") + &body(22) + "." + &body(43)),
        ("cloudflare", joined("cf<>ut_") + &body(46)),
        ("cloudflare", joined("cf<>at_") + &body(46)),
        ("cloudflare", joined("cf<>k_") + &body(46)),
        ("cloudflare", joined("cf<>oat_") + &body(40)),
        ("slack", joined("xa<>pp-1-") + &body(8)),
        ("digitalocean", joined("do<>o_v1_") + &body(64)),
        ("digitalocean", joined("do<>p_v1_") + &body(64)),
        ("digitalocean", joined("do<>r_v1_") + &body(64)),
        ("huggingface", joined("h<>f_") + &body(34)),
        ("pypi", joined("py<>pi-AgEI") + &body(61)),
        ("gitlab", joined("gl<>cbt-") + &body(20)),
        ("gitlab", joined("gl<>rt-") + &body(20)),
        ("gitlab", joined("gl<>soat-") + &body(20)),
        ("gitlab", joined("gl<>agent-") + &body(50)),
        ("atlassian", joined("ATA<>TT3x") + &body(180)),
        ("atlassian", joined("AT<>BB") + &body(32)),
        ("slack", joined("xo<>xc-") + &body(40)),
        ("slack", joined("xo<>xd-") + &body(40)),
        (
            "discord_bot",
            "M".to_owned() + &body(23) + "." + &body(6) + "." + &body(38),
        ),
        ("matrix", joined("sy<>t_") + &body(30)),
        ("matrix", joined("ma<>t_") + &body(36)),
    ];
    for (name, key) in keys {
        let shape = standard(name);
        for line in [
            key.clone(),
            format!("KEY={key}"),
            format!("\"key\": \"{key}\","),
            format!("Authorization: {key}"),
            format!(r"said:\n{key}"),
            format!("key%3D{key}&a=b"),
        ] {
            assert_eq!(found(&shape, &line), [key.as_str()], "{name} in {line}");
        }
    }
}

#[test]
fn what_only_starts_like_a_vendors_key_is_left() {
    let near = [
        (
            "anthropic",
            "export ANTHROPIC_API_KEY=sk-ant-...".to_owned(),
        ),
        ("anthropic", joined("sk-<>ant-api03-") + &body(19)),
        ("anthropic", joined("sk-<>ant-") + &body(40)),
        (
            "openai",
            "a task-specific tool, a desk-admin-panel-component".to_owned(),
        ),
        ("openai", "task-".to_owned() + &body(48)),
        (
            "openai",
            "sk-admin-panel-component-wrapper-for-review".to_owned(),
        ),
        (
            "openai",
            "use sk-learn-and-its-examples-for-classification".to_owned(),
        ),
        ("openai", joined("sk-<>proj-") + &body(19)),
        ("openai", joined("sk-<>") + &body(31)),
        ("linear", joined("lin_<>api_") + &body(39)),
        ("linear", joined("lin_<>wh_") + &body(40)),
        (
            "npm",
            "npm_config_cache npm_package_name npm_lifecycle_event".to_owned(),
        ),
        ("npm", joined("npm_<>") + &body(35)),
        ("shopify", joined("shp<>at_") + &body(31)),
        ("sendgrid", "SG.example.com and SG.mail.send".to_owned()),
        ("sendgrid", joined("S<>G.") + &body(22) + "." + &body(39)),
        ("cloudflare", joined("cf<>ut_") + &body(39)),
        (
            "cloudflare",
            "cfoat_ is what wrangler login hands out".to_owned(),
        ),
        (
            "slack",
            "an xapp-component-library and xapp-1-short".to_owned(),
        ),
        ("digitalocean", joined("do<>p_v1_") + &body(63)),
        ("digitalocean", joined("do<>x_v1_") + &body(64)),
        (
            "huggingface",
            "pip install hf_transfer hf_xet and an itself_".to_owned(),
        ),
        ("huggingface", joined("h<>f_") + &body(33)),
        ("pypi", "a pypi-server and its pypi-AgEI".to_owned()),
        ("pypi", joined("py<>pi-AgEI") + &body(60)),
        ("gitlab", joined("gl<>rt-") + &body(19)),
        ("gitlab", joined("gl<>xyz-") + &body(20)),
        ("atlassian", joined("AT<>BB") + &body(23)),
        (
            "discord_bot",
            "x".to_owned() + "M" + &body(23) + "." + &body(6) + "." + &body(27),
        ),
        (
            "discord_bot",
            "M".to_owned() + &"a".repeat(23) + ".abcdef." + &"a".repeat(27),
        ),
        (
            "matrix",
            "a format_specification_for_numbers_and_dates".to_owned(),
        ),
        ("matrix", "mat_transform_matrix_values_here".to_owned()),
    ];
    for (name, line) in near {
        assert_eq!(found(&standard(name), &line), none(), "{name} in {line}");
    }
}

#[test]
fn an_iban_is_taken_where_its_checksum_holds() {
    let iban = standard("iban");
    for (line, taken) in [
        ("IBAN NL91ABNA0417164300 voor", "NL91ABNA0417164300"),
        ("IBAN: NL91 ABNA 0417 1643 00.", "NL91 ABNA 0417 1643 00"),
        ("rekening BE68 5390 0754 7034 2026", "BE68 5390 0754 7034"),
        (
            "/IBAN/DE89370400440532013000/BIC/",
            "DE89370400440532013000",
        ),
        (r"to:\nGB29NWBK60161331926819", "GB29NWBK60161331926819"),
        ("iban%3DNO9386011117947", "NO9386011117947"),
        ("NL91ABNA0417164300", "NL91ABNA0417164300"),
    ] {
        assert_eq!(found(&iban, line), [taken], "{line}");
    }
    for line in [
        "IBAN NL91ABNA0417164301",
        "IBAN NL00BANK0123456789",
        "XNL91ABNA0417164300",
        "NL91ABNA0417164300X",
        ":25:NL91ABNA0417164300EUR",
        "nl91abna0417164300",
        "RF18539007547034",
        "order AB12CDEF3456789012 shipped",
        "NL91 ABNA 0417 1643 0012",
    ] {
        assert_eq!(found(&iban, line), none(), "{line}");
    }
}

#[test]
fn a_bsn_is_taken_where_its_eleven_test_holds() {
    let bsn = standard("bsn");
    for (line, taken) in [
        ("BSN 123456782.", "123456782"),
        ("bsn=111222333&a=b", "111222333"),
        ("\"bsn\": \"123456782\"", "123456782"),
        ("%20123456782", "123456782"),
        (r"\n123456782", "123456782"),
        ("burgerservicenummer: 123456782, geboren", "123456782"),
        ("(123456782)", "123456782"),
    ] {
        assert_eq!(found(&bsn, line), [taken], "{line}");
    }
    for line in [
        "order 123456789 shipped",
        "123456782,50 euro",
        "1.123456782",
        "3.141592653",
        "order-123456782",
        "user_123456782",
        "1234567820",
        "12345678",
        "a123456782",
        "123456782ms",
        "1234.56.782",
        "000000000",
    ] {
        assert_eq!(found(&bsn, line), none(), "{line}");
    }
}

#[test]
fn a_checksum_keeps_its_value_and_a_proof_is_asked_of_it() {
    let shape = Shape::new("account", "account ([A-Z0-9 ]+)")
        .unwrap()
        .checked_by(Checksum::Iban);
    assert_eq!(
        found(&shape, "account BE68 5390 0754 7034 2026"),
        ["BE68 5390 0754 7034"]
    );
    let proven = shape.proven_by("^NL").unwrap();
    assert_eq!(found(&proven, "account BE68 5390 0754 7034"), none());
    assert_eq!(
        found(&proven, "account NL91 ABNA 0417 1643 00"),
        ["NL91 ABNA 0417 1643 00"]
    );
}

/// A URL with `secret` in its path, written as a line of a log, as JSON
/// writes it with `\/`, and inside another URL's query.
fn written_ways(url: &str) -> [String; 4] {
    [
        url.to_owned(),
        format!("POST {url} 200"),
        format!(r#"{{"url":"{}"}}"#, url.replace('/', r"\/")),
        format!(
            "https://app.example/?hook={}&a=b",
            url.replace(':', "%3A").replace('/', "%2F")
        ),
    ]
}

#[test]
fn a_webhooks_secret_is_taken_from_its_path() {
    let secret = joined("n0tAr3al<>Sec4et") + &body(16);
    let cases = [
        (
            "slack_webhook",
            joined("https://hooks.sl<>ack.com/services/T0ABCDEFG/B0ABCDEFG/") + &secret,
            secret.clone(),
        ),
        (
            "slack_webhook",
            joined("https://hooks.sl<>ack.com/workflows/T0ABCDEFG/A0ABCDEFG/123456789/") + &secret,
            secret.clone(),
        ),
        (
            "slack_webhook",
            joined("https://hooks.sl<>ack.com/triggers/T0ABCDEFG/123456789/") + &secret,
            secret.clone(),
        ),
        (
            "slack_webhook",
            joined("https://hooks.sl<>ack-gov.com/services/T0ABCDEFG/B0ABCDEFG/") + &secret,
            secret.clone(),
        ),
        (
            "discord_webhook",
            joined("https://disc<>ord.com/api/webhooks/123456789012345678/") + &secret,
            secret.clone(),
        ),
        (
            "discord_webhook",
            joined("https://canary.disc<>ordapp.com/api/v10/webhooks/123456789012345678/")
                + &secret
                + "?wait=true",
            secret.clone(),
        ),
        (
            "discord_webhook",
            joined("https://disc<>ord.com/api/v10/interactions/123456789012345678/")
                + &secret
                + "/callback",
            secret.clone(),
        ),
        (
            "telegram_bot",
            joined("https://api.tele<>gram.org/bot123456789:") + &secret + &body(3) + "/getMe",
            joined("123456789:") + &secret + &body(3),
        ),
        (
            "telegram_bot",
            joined("http://localhost:8081/file/bot123456789:") + &secret + &body(3) + "/a.jpg",
            joined("123456789:") + &secret + &body(3),
        ),
        (
            "path_key",
            joined("https://maker.if<>ttt.com/trigger/door/with/key/") + &secret,
            secret.clone(),
        ),
        (
            "path_key",
            "https://api.example/v1/api_key/".to_owned() + &secret + "/items",
            secret.clone(),
        ),
    ];
    for (name, url, taken) in cases {
        let shape = standard(name);
        for line in written_ways(&url) {
            let taken = if line.contains("%2F") {
                taken.replace(':', "%3A")
            } else {
                taken.clone()
            };
            assert_eq!(found(&shape, &line), [taken], "{name} in {line}");
        }
    }
}

#[test]
fn a_teams_webhook_loses_what_follows_incoming_webhook() {
    let id = "8c1f3a2e-4b5d-4e6f-9a0b-1c2d3e4f5a6b";
    let hook = "0123456789abcdef0123456789abcdef";
    let signed = joined("V2n0tAr3al<>Sig") + &body(30);
    for tail in [String::new(), format!("/{signed}")] {
        let taken = format!("{hook}/{id}{tail}");
        let url = joined("https://contoso.webhook.off<>ice.com/webhookb2/")
            + &format!("{id}@{id}/IncomingWebhook/{taken}");
        for line in written_ways(&url) {
            let slash = if line.contains("%2F") {
                "%2F"
            } else if line.contains(r"\/") {
                r"\/"
            } else {
                "/"
            };
            let taken = taken.replace('/', slash);
            assert_eq!(found(&standard("teams_webhook"), &line), [taken], "{line}");
        }
    }
    let near = joined("https://contoso.webhook.off<>ice.com/webhookb2/") + "{group}@{tenant}";
    assert_eq!(found(&standard("teams_webhook"), &near), none());
}

#[test]
fn what_only_looks_like_a_webhook_is_left() {
    let near = [
        (
            "slack_webhook",
            joined("https://hooks.sl<>ack.com/services/T000/B000/XXXX"),
        ),
        ("slack_webhook", joined("see https://api.sl<>ack.com/apps")),
        (
            "discord_webhook",
            joined("POST https://disc<>ord.com/api/webhooks/{webhook.id}/{webhook.token}"),
        ),
        (
            "discord_webhook",
            joined("https://disc<>ord.com/api/channels/123456789012345678/") + &body(30),
        ),
        (
            "telegram_bot",
            joined("https://api.tele<>gram.org/bot<token>/getMe"),
        ),
        ("telegram_bot", "/bot/help and /robots.txt".to_owned()),
        ("telegram_bot", joined("/bot123:short")),
        ("path_key", "POST /oauth/token/revoke".to_owned()),
        (
            "path_key",
            "GET /settings/api-key/rotate-every-ninety-days".to_owned(),
        ),
        ("path_key", "/keys/".to_owned() + &body(30)),
        ("path_key", "/monkey/".to_owned() + &body(30)),
    ];
    for (name, line) in near {
        assert_eq!(found(&standard(name), &line), none(), "{name} in {line}");
    }
}

#[test]
fn a_segment_after_a_prefix_the_caller_names_is_taken() {
    let hooks = Shape::segment_after("hooks", "/hooks/").unwrap();
    assert_eq!(hooks.name(), "hooks");
    for (line, taken) in [
        ("https://chat.example/hooks/abc", vec!["abc"]),
        ("POST /hooks/abc?x=1 200", vec!["abc"]),
        ("/hooks/abc#top", vec!["abc"]),
        ("/hooks/abc/more", vec!["abc"]),
        ("'https://chat.example/hooks/abc', other", vec!["abc"]),
        (
            r#"{"url":"https:\/\/chat.example\/hooks\/abc\/more"}"#,
            vec!["abc"],
        ),
        (
            "?u=https%3A%2F%2Fchat.example%2Fhooks%2Fabc%2Fmore",
            vec!["abc"],
        ),
        ("/hooks/a%3Db%2fc", vec!["a%3Db"]),
        ("/hooks/a=b:c@d!$*+~.-_", vec!["a=b:c@d!$*+~.-_"]),
        ("/hooks/a /hooks/b", vec!["a", "b"]),
        ("/hooks/password", vec!["password"]),
        ("/hooks/", vec![]),
        ("/hooks/?x", vec![]),
        ("/webhooks/abc", vec![]),
        ("/HOOKS/abc", vec![]),
    ] {
        assert_eq!(found(&hooks, line), taken, "{line}");
    }
    let glued = Shape::segment_after("bot", "api.example/bot").unwrap();
    assert_eq!(
        found(&glued, "https://api.example/bot12:ab/getMe"),
        ["12:ab"]
    );
    assert_eq!(found(&glued, "https://api.example/bots/x"), ["s"]);
    let signs = Shape::segment_after("signs", r"/v1.0/(a|b)+[c]{d}^$*?\/").unwrap();
    assert_eq!(found(&signs, r"/v1.0/(a|b)+[c]{d}^$*?\/x"), ["x"]);
    assert_eq!(found(&signs, "/v1x0/(a|b)+[c]{d}^$*?\\/x"), none());
}

#[test]
fn a_prefix_no_url_writes_is_refused() {
    for prefix in ["", "/a b/", "/a\tb/", "/é/", "/a\n"] {
        assert!(
            matches!(
                Shape::segment_after("ours", prefix),
                Err(RuleError::Pattern { name, reason }) if name == "ours" && reason.contains("prefix")
            ),
            "{prefix:?}"
        );
    }
    let long = "/a".repeat(1000);
    assert!(
        matches!(
            Shape::segment_after("ours", &long),
            Err(RuleError::Pattern { name, reason }) if name == "ours" && reason.contains("too long")
        ),
        "a prefix too long to read"
    );
}

/// How far a search for `pattern` looks from `at`, and where what it finds ends.
///
/// The search `regex` does, one byte at a time: every way the pattern can still
/// match is a thread, the ones before are preferred, and it stops where none is
/// left.
fn search(nfa: &NFA, text: &[u8], at: usize) -> (usize, Option<usize>) {
    let mut threads = Vec::new();
    let mut found = None;
    for now in at..=text.len() {
        if found.is_none() {
            follow(nfa, text, now, nfa.start_anchored(), &mut threads);
        }
        let mut next = Vec::new();
        for id in threads {
            let to = match nfa.state(id) {
                State::Match { .. } => {
                    found = Some(now);
                    break;
                }
                State::ByteRange { trans } => trans.matches(text, now).then_some(trans.next),
                State::Sparse(sparse) => sparse.matches(text, now),
                State::Dense(dense) => dense.matches(text, now),
                _ => None,
            };
            if let Some(to) = to {
                follow(nfa, text, now.saturating_add(1), to, &mut next);
            }
        }
        threads = next;
        if found.is_some() && threads.is_empty() {
            return (now.saturating_sub(at), found);
        }
    }
    (text.len().saturating_sub(at), found)
}

/// Adds where a thread at `id` can read a byte.
fn follow(nfa: &NFA, text: &[u8], at: usize, id: StateID, threads: &mut Vec<StateID>) {
    if threads.contains(&id) {
        return;
    }
    threads.push(id);
    match nfa.state(id) {
        State::Union { alternates } => {
            for id in alternates {
                follow(nfa, text, at, *id, threads);
            }
        }
        State::BinaryUnion { alt1, alt2 } => {
            follow(nfa, text, at, *alt1, threads);
            follow(nfa, text, at, *alt2, threads);
        }
        State::Capture { next, .. } => follow(nfa, text, at, *next, threads),
        State::Look { look, next } => {
            let holds = match look {
                Look::Start => at == 0,
                _ => at == text.len(),
            };
            if holds {
                follow(nfa, text, at, *next, threads);
            }
        }
        _ => {}
    }
}

#[test]
fn no_shape_that_ships_looks_much_further_than_it_removes() {
    let ascii = syntax::Config::new().unicode(false).utf8(false);
    let patterns = SHAPES
        .iter()
        .flat_map(|(_, pattern, proof, _)| [Some(*pattern), *proof])
        .flatten();
    for pattern in patterns {
        let nfa = NFA::compiler()
            .syntax(ascii)
            .configure(NFA::config().utf8(false))
            .build(pattern)
            .unwrap();
        let found_in = compiled("", pattern).unwrap();
        for part in pairs() {
            let text = part.repeat(300_usize.div_ceil(part.len()));
            // One search that finds nothing is linear whatever it looks for.
            if !found_in.is_match(part.repeat(4).as_bytes()) {
                continue;
            }
            let (mut at, mut looked) = (0, 0);
            while let (far, Some(end)) = search(&nfa, text.as_bytes(), at) {
                looked += far;
                at = end.max(at + 1);
            }
            assert!(looked < 3 * text.len(), "{pattern} {part:?} {looked}");
        }
    }
}

/// Where a search for `nfa` that starts at `at` and goes back to try another way
/// wherever one is left, as PCRE and JavaScript do, finds its end. Every state it
/// enters is counted in `steps`, and it gives up past `most`.
fn back(
    nfa: &NFA,
    text: &[u8],
    id: StateID,
    at: usize,
    steps: &mut usize,
    most: usize,
) -> Option<usize> {
    *steps = (*steps).saturating_add(1);
    if *steps > most {
        return None;
    }
    let mut go = |id, at| back(nfa, text, id, at, steps, most);
    match nfa.state(id) {
        State::Match { .. } => Some(at),
        State::ByteRange { trans } => trans
            .matches(text, at)
            .then(|| go(trans.next, at.saturating_add(1)))
            .flatten(),
        State::Sparse(sparse) => sparse
            .matches(text, at)
            .and_then(|next| go(next, at.saturating_add(1))),
        State::Dense(dense) => dense
            .matches(text, at)
            .and_then(|next| go(next, at.saturating_add(1))),
        State::Union { alternates } => alternates.iter().find_map(|id| go(*id, at)),
        State::BinaryUnion { alt1, alt2 } => go(*alt1, at).or_else(|| go(*alt2, at)),
        State::Capture { next, .. } => go(*next, at),
        State::Look { look, next } => {
            let holds = match look {
                Look::Start => at == 0,
                _ => at == text.len(),
            };
            holds.then(|| go(*next, at)).flatten()
        }
        State::Fail => None,
    }
}

/// PCRE and JavaScript have neither the machine `regex` searches with nor a way
/// to keep from going back, and the patterns are written for every engine to
/// read: the TypeScript twin searches with JavaScript's.
///
/// A step is a state of the pattern tried at a place, and a line may take
/// twenty for each of its bytes: a JWT's pattern reads the run of base64url
/// after a place it may start at once for each of the up to four ways a name
/// glued in front of it can be parted, and each of those reads takes a few
/// steps a byte. A pattern that goes back further reads a line again for
/// each place, and takes some hundreds.
#[test]
fn no_pattern_that_ships_goes_back_further_than_a_line_is_long() {
    let ascii = syntax::Config::new().unicode(false).utf8(false);
    let patterns = SHAPES
        .iter()
        .flat_map(|(_, pattern, proof, _)| [Some(*pattern), *proof])
        .chain([Some(RANDOM), Some(block::WITHIN)])
        .flatten();
    for pattern in patterns {
        let nfa = NFA::compiler()
            .syntax(ascii)
            .configure(NFA::config().utf8(false))
            .build(pattern)
            .unwrap();
        for part in pairs() {
            let text = part.repeat(240_usize.div_ceil(part.len()));
            let text = text.as_bytes();
            let most = 20 * text.len();
            let (mut at, mut steps) = (0, 0);
            while at <= text.len() && steps <= most {
                match back(&nfa, text, nfa.start_anchored(), at, &mut steps, most) {
                    Some(end) => at = end.max(at + 1),
                    None => at += 1,
                }
            }
            assert!(steps <= most, "{pattern} {part:?}");
        }
    }
}

/// The shapes whose prefix the path rule of `lunarlight-secret` has no row for, and why.
const WITHOUT_A_ROW: &[(&str, &str)] = &[
    ("private_key", "a block of lines, which no path holds"),
    (
        "authorization",
        "a header and its value, which `http` shows by a rule of its own",
    ),
    ("scheme", "a header's value, as the one above"),
    (
        "login",
        "an address's login, which that rule finds by its `://` and its `@`",
    ),
    ("query", "a query, which goes whole"),
    (
        "slack_webhook",
        "a URL of one host, whose token is told by its letters",
    ),
    (
        "discord_webhook",
        "a URL of one host, whose token is told by its letters",
    ),
    (
        "teams_webhook",
        "a URL of one host, whose ids are told by their letters",
    ),
    (
        "telegram_bot",
        "a number is what the token opens with, so it is told by its letters",
    ),
    (
        "path_key",
        "what follows a credential's name, which that rule withholds whatever it is",
    ),
    ("netrc", "a line of a file"),
    ("jwt", "that rule looks for one by this same pattern"),
    (
        "discord_bot",
        "a token that opens with a capital alone, as words do, told by its three parts",
    ),
    ("iban", "an account's number, which is no credential"),
    ("bsn", "a person's number, which is no credential"),
];

/// What a shape has in front of its prefix, where the prefix may end a word.
const LEAD: &str = before!();

/// What a match opens with, and whether that is the whole of what was read.
type Opening = (String, bool);

/// The texts a match of the alternatives at the front of `pattern` opens with.
fn alternatives(pattern: &mut Peekable<Chars<'_>>) -> Vec<Opening> {
    let mut found = sequence(pattern);
    while pattern.next_if_eq(&'|').is_some() {
        found.extend(sequence(pattern));
    }
    found
}

/// The same of one alternative: its characters, its groups and its classes of
/// single characters, up to the first class with a range in it or a count.
fn sequence(pattern: &mut Peekable<Chars<'_>>) -> Vec<Opening> {
    let mut openings = vec![(String::new(), true)];
    while let Some(character) = pattern.next_if(|character| !matches!(character, '|' | ')')) {
        let read = match character {
            '(' => {
                if pattern.next_if_eq(&'?').is_some() {
                    assert_eq!(pattern.next(), Some(':'), "a group that is not counted");
                }
                let inner = alternatives(pattern);
                assert_eq!(pattern.next(), Some(')'), "a group ends");
                Some(inner)
            }
            '[' => {
                let class: String = pattern.by_ref().take_while(|next| *next != ']').collect();
                let single = !class.contains(['-', '^']);
                single.then(|| class.chars().map(|one| (one.to_string(), true)).collect())
            }
            '\\' => {
                let escaped = pattern.next().unwrap();
                (!escaped.is_alphanumeric()).then(|| vec![(escaped.to_string(), true)])
            }
            '^' => None,
            _ => Some(vec![(character.to_string(), true)]),
        };
        let counted = match pattern.next_if(|next| matches!(next, '{' | '*' | '+' | '?')) {
            Some('{') => pattern.by_ref().take_while(|next| *next != '}').count() > 0,
            Some(_) => true,
            None => false,
        };
        let read = read.filter(|_| !counted);
        openings = openings
            .into_iter()
            .flat_map(|(front, open)| match &read {
                Some(read) if open => read
                    .iter()
                    .map(|(next, open)| (format!("{front}{next}"), *open))
                    .collect(),
                _ => vec![(front, false)],
            })
            .collect();
    }
    openings
}

/// A path withholds each vendor's key that is redacted, and each that a path withholds is
/// redacted: the two lists never part.
#[test]
fn each_prefix_of_a_shape_has_its_row_in_the_path_rule_and_each_row_its_shape() {
    for (name, why) in WITHOUT_A_ROW {
        let named = SHAPES.iter().any(|(shape, ..)| shape == name);
        assert!(named, "{name}, {why}, is a shape");
    }
    let mut prefixes = BTreeSet::new();
    for (name, pattern, ..) in SHAPES {
        if WITHOUT_A_ROW.iter().any(|(without, _)| without == name) {
            continue;
        }
        let pattern = pattern.strip_prefix(LEAD).unwrap_or(pattern);
        for (prefix, _) in alternatives(&mut pattern.chars().peekable()) {
            let row = KEY_PREFIXES.iter().any(|key| key.prefix == prefix);
            assert!(row, "`{prefix}` of {name} has a row in `KEY_PREFIXES`");
            prefixes.insert(prefix);
        }
    }
    for key in KEY_PREFIXES {
        let row = key.prefix;
        assert!(prefixes.contains(row), "`{row}` has a shape");
    }
}
