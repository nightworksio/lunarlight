use std::sync::Arc;

use lunarlight_http::Method;
use lunarlight_secret::EnvSecrets;
use lunarlight_settings::{Error, FaultKind};
use lunarlight_socket::Dial;
use lunarlight_testkit::{
    FakeRandom, ScriptedDialer, ScriptedHttp, StoppedClock, StoppedTimer, pairs,
};

use super::*;
use crate::error::MailErrorKind;
use crate::testing::{FROM, answer, clock, mail, run};

/// An environment of `variables`.
fn set(variables: &[(&str, &str)]) -> EnvSecrets {
    EnvSecrets::from_vars(pairs(variables))
}

/// The mailer `ways` makes of an environment of `variables`, or every
/// variable it cannot use.
fn mailer(
    ways: Ways,
    variables: &[(&str, &str)],
    clock: StoppedClock,
) -> Result<Mailer<AnyTransport, StoppedClock, FakeRandom>, Error> {
    let secrets = set(variables);
    let mut from = Reader::new(&secrets);
    let random = FakeRandom::of([0xab; 16]);
    let mailer = run(ways.mailer(&mut from, clock, random));
    from.finish(|| mailer)
}

/// A program that sends through a provider alone, which no test that takes it
/// asks anything of.
fn providers() -> Ways {
    Ways::api(ScriptedHttp::default().strays_answered())
}

/// A program that sends through a server alone, and its dialer, which is
/// asked for no connection as the settings are read.
fn servers() -> (Ways, Arc<ScriptedDialer>) {
    let clock = clock();
    let timer = StoppedTimer::new(&clock);
    let dialer = Arc::new(ScriptedDialer::default());
    (Ways::smtp(Arc::clone(&dialer), clock, timer), dialer)
}

/// Each variable of `variables` that `ways` cannot use, as it is told.
fn faults(ways: Ways, variables: &[(&str, &str)]) -> Vec<String> {
    let refused = mailer(ways, variables, clock()).err();
    told(refused.as_ref())
}

/// Each fault of `error`, where there is one, as it is told.
fn told(error: Option<&Error>) -> Vec<String> {
    let faults = error.map(Error::faults).unwrap_or_default();
    faults.iter().map(Fault::to_string).collect()
}

/// The server an environment of `variables` names, greeted as the tests'
/// domain, and what was wrong with it.
fn server(variables: &[(&str, &str)]) -> (Option<Smtp>, Vec<String>) {
    let secrets = set(variables);
    let mut from = Reader::new(&secrets);
    let server = run(Settings { from: &mut from }.server("notes.example"));
    match from.finish(|| server) {
        Ok(server) => (Some(server), Vec::new()),
        Err(error) => (None, told(Some(&error))),
    }
}

const NONE: [String; 0] = [];

/// The server the tests' mail is submitted to.
const SMTP: &str = "smtp.notes.example";

/// What sending the tests' mail as `variables` say asked of a provider at
/// `url`: its headers and its body.
fn asked(url: &str, variables: &[(&str, &str)]) -> (String, String) {
    let taken = answer(200, r#"{"id":"a","MessageID":"a"}"#, None);
    let http = Arc::new(ScriptedHttp::default().answering(Method::Post, url, taken));
    let mailer = mailer(Ways::api(Arc::clone(&http)), variables, clock()).unwrap();
    assert!(run(mailer.send(mail())).is_ok(), "{url}");
    assert_eq!(http.finish(), Ok(()));
    let request = http.sent().remove(0);
    let headers = ["X-Postmark-Server-Token", "Authorization", "User-Agent"]
        .iter()
        .filter_map(|name| request.headers.get(name))
        .map(|value| value.expose().to_string());
    let headers: Vec<String> = headers.collect();
    let body = String::from_utf8_lossy(&request.body).into_owned();
    (headers.join("|"), body)
}

#[test]
fn an_environment_names_the_provider_its_key_and_whom_the_mail_is_from() {
    let from = ("MAIL_FROM", FROM);
    let postmark = [
        ("MAIL_THROUGH", "postmark"),
        from,
        ("POSTMARK_TOKEN", "server-token"),
        ("MAIL_REPLY_TO", "help@notes.example"),
    ];
    let (headers, body) = asked("https://api.postmarkapp.com/email", &postmark);
    assert_eq!(headers, "server-token");
    assert!(body.contains("hello@notes.example"), "{body}");
    assert!(body.contains("help@notes.example"), "{body}");
    let resend = [
        ("MAIL_THROUGH", "resend"),
        from,
        ("RESEND_API_KEY", "re_1"),
        ("MAIL_DOMAIN", "mail.notes.example"),
    ];
    let (headers, _) = asked("https://api.resend.com/emails", &resend);
    // Resend refuses a request that does not say who sends it.
    assert_eq!(headers, "Bearer re_1|mail.notes.example");
}

#[test]
fn mailgun_is_asked_in_its_region_for_its_domain() {
    let mailgun = [
        ("MAIL_THROUGH", "mailgun"),
        ("MAIL_FROM", FROM),
        ("MAILGUN_API_KEY", "key-1"),
        ("MAILGUN_DOMAIN", "mg.notes.example"),
        ("MAILGUN_BASE", "https://api.eu.mailgun.net"),
    ];
    let path = "/v3/mg.notes.example/messages.mime";
    let (headers, body) = asked(&format!("https://api.eu.mailgun.net{path}"), &mailgun);
    // `api:key-1`, as HTTP Basic carries it.
    assert_eq!(headers, "Basic YXBpOmtleS0x");
    // Its id is at the domain of whom it is from, where none is named.
    assert!(body.contains("@notes.example>"), "{body}");
    asked(&format!("https://api.mailgun.net{path}"), &mailgun[..4]);
}

#[test]
fn an_environment_names_a_server_and_it_is_dialed() {
    let dial = Dial::tls(SMTP, 2465).unwrap();
    let dialer = Arc::new(ScriptedDialer::default().unreached(&dial));
    let clock = clock();
    let timer = StoppedTimer::new(&clock);
    let ways = providers().or_smtp(Arc::clone(&dialer), clock.clone(), timer);
    let variables = [
        ("MAIL_THROUGH", "smtp"),
        ("MAIL_FROM", FROM),
        ("SMTP_HOST", SMTP),
        ("SMTP_PORT", "2465"),
    ];
    let mailer = mailer(ways, &variables, clock).unwrap();
    let unsent = run(mailer.send(mail())).unwrap_err();
    assert_eq!(unsent.reason(), MailErrorKind::Undelivered);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_server_is_reached_as_its_security_says_and_signed_in_to() {
    let made = |opening| Smtp::new(SMTP, opening, "notes.example").unwrap();
    let host = ("SMTP_HOST", SMTP);
    let (tls, told) = server(&[host]);
    assert_eq!((tls, told), (Some(made(Opening::Tls)), vec![]));
    for (security, opening) in [
        ("tls", Opening::Tls),
        ("starttls", Opening::StartTls),
        ("none", Opening::Plain),
    ] {
        let (server, told) = server(&[host, ("SMTP_SECURITY", security)]);
        assert_eq!(server, Some(made(opening)), "{security}");
        assert_eq!(told, NONE);
    }
    let (server, told) = server(&[
        host,
        ("SMTP_USERNAME", "notes"),
        ("SMTP_PASSWORD", "hunter2"),
    ]);
    let password = Secret::named("SMTP_PASSWORD", "hunter2".to_owned());
    let auth = Auth::plain("notes", password).unwrap();
    assert_eq!(server, Some(made(Opening::Tls).signing_in(auth)));
    assert_eq!(told, NONE);
    let shown = format!("{server:?}");
    assert!(shown.contains("[REDACTED:SMTP_PASSWORD]"), "{shown}");
    assert!(!shown.contains("hunter2"), "{shown}");
}

#[test]
fn a_server_s_every_fault_is_told_and_no_value() {
    let (none, told) = server(&[
        ("SMTP_HOST", "smtp notes"),
        ("SMTP_PORT", "0"),
        ("SMTP_SECURITY", "ssl"),
        ("SMTP_PASSWORD", "hunter2\0"),
    ]);
    assert_eq!(none, None);
    assert_eq!(
        told,
        [
            "SMTP_SECURITY is not tls, starttls or none",
            "SMTP_PORT is not a port, from 1 to 65535",
            "SMTP_HOST is not a host name, such as notes.example",
            "SMTP_PASSWORD is not text without a NUL",
            "SMTP_USERNAME is missing",
        ]
    );
    let (_, told) = server(&[("SMTP_USERNAME", "no\0tes")]);
    assert_eq!(
        told,
        [
            "SMTP_HOST is missing",
            "SMTP_USERNAME is not text without a NUL",
            "SMTP_PASSWORD is missing",
        ]
    );
    // A password goes over no connection in the clear.
    let (_, told) = server(&[
        ("SMTP_HOST", SMTP),
        ("SMTP_SECURITY", "none"),
        ("SMTP_USERNAME", "notes"),
    ]);
    assert_eq!(
        told,
        [
            "SMTP_SECURITY is not tls or starttls, and a password is sent over no other",
            "SMTP_PASSWORD is missing",
        ]
    );
}

#[test]
fn a_way_the_program_cannot_send_is_refused_by_the_ways_it_can() {
    let through = |ways: Ways, way: &str| {
        let variables = [("MAIL_THROUGH", way), ("MAIL_FROM", FROM)];
        faults(ways, &variables).remove(0)
    };
    let api = "MAIL_THROUGH is not postmark, resend or mailgun, the ways this program sends mail";
    assert_eq!(through(providers(), "smtp"), api);
    let smtp = "MAIL_THROUGH is not smtp, the one way this program sends mail";
    for way in ["postmark", "resend", "mailgun"] {
        let (ways, dialer) = servers();
        assert_eq!(through(ways, way), smtp);
        assert_eq!(dialer.finish(), Ok(()));
    }
    let both =
        "MAIL_THROUGH is not smtp, postmark, resend or mailgun, the ways this program sends mail";
    let (ways, dialer) = servers();
    let either = ways.or_api(ScriptedHttp::default());
    assert_eq!(format!("{either:?}"), "Ways { smtp: true, api: true }");
    assert_eq!(through(either, "sendmail"), both);
    assert_eq!(dialer.finish(), Ok(()));
    assert_eq!(
        format!("{:?}", providers()),
        "Ways { smtp: false, api: true }"
    );
}

#[test]
fn every_fault_is_told_at_once_whichever_way_is_named() {
    let key = "is not a key as the provider writes one, with no space or line end";
    let wrong = [
        ("MAIL_FROM", "Notes"),
        ("MAIL_REPLY_TO", "a@b.example, c@d.example"),
        ("MAIL_DOMAIN", "notes example"),
        ("POSTMARK_TOKEN", "hunter2\n"),
        ("RESEND_API_KEY", "hunter2\n"),
        ("MAILGUN_API_KEY", "hunter2\n"),
        ("MAILGUN_BASE", "http://mailgun.example"),
    ];
    let mailbox = "is not one address, with or without a name, such as Notes <hello@notes.example>";
    let common = [
        format!("MAIL_FROM {mailbox}"),
        format!("MAIL_REPLY_TO {mailbox}"),
        "MAIL_DOMAIN is not a host name, such as notes.example".to_owned(),
    ];
    for (way, own) in [
        ("postmark", vec![format!("POSTMARK_TOKEN {key}")]),
        ("resend", vec![format!("RESEND_API_KEY {key}")]),
        (
            "mailgun",
            vec![
                format!("MAILGUN_API_KEY {key}"),
                "MAILGUN_BASE is not an https address, such as https://api.eu.mailgun.net"
                    .to_owned(),
                "MAILGUN_DOMAIN is missing".to_owned(),
            ],
        ),
    ] {
        let mut variables = vec![("MAIL_THROUGH", way)];
        variables.extend(wrong);
        let told = faults(providers(), &variables);
        assert_eq!(told, [common.to_vec(), own].concat(), "{way}");
    }
}

#[test]
fn a_domain_that_cannot_be_read_from_whom_the_mail_is_from_is_no_second_fault() {
    let variables = [
        ("MAIL_THROUGH", "postmark"),
        ("POSTMARK_TOKEN", "t"),
        ("MAIL_FROM", ""),
    ];
    // What is set to nothing is not set.
    assert_eq!(faults(providers(), &variables), ["MAIL_FROM is missing"]);
}

#[test]
fn a_fault_that_leaves_a_whole_mailer_is_refused_all_the_same() {
    let postmark = [
        ("MAIL_THROUGH", "postmark"),
        ("MAIL_FROM", FROM),
        ("POSTMARK_TOKEN", "t"),
        ("MAIL_REPLY_TO", "nobody"),
    ];
    let told = faults(providers(), &postmark);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("MAIL_REPLY_TO is not "), "{told:?}");
    let smtp = [
        ("MAIL_THROUGH", "smtp"),
        ("MAIL_FROM", FROM),
        ("SMTP_HOST", SMTP),
        ("SMTP_PORT", "65536"),
    ];
    let port = "SMTP_PORT is not a port, from 1 to 65535";
    let (ways, dialer) = servers();
    assert_eq!(faults(ways, &smtp), [port]);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_mailer_is_one_more_of_the_program_s_settings() {
    let secrets = set(&[("MAIL_THROUGH", "postmark"), ("MAIL_FROM", FROM)]);
    let mut from = Reader::new(&secrets).given(["POSTMARK_TOKE"]);
    let listen = run(from.needed::<String>("LISTEN"));
    let random = FakeRandom::of([0xab; 16]);
    let mailer = run(providers().mailer(&mut from, clock(), random));
    let first = mailer.as_ref().err().unwrap();
    assert_eq!(
        (first.name(), first.kind()),
        ("POSTMARK_TOKEN", FaultKind::Missing)
    );
    let refused = from.finish(|| {
        listen?;
        mailer?;
        Ok(())
    });
    let error = refused.unwrap_err();
    assert_eq!(
        error.to_string(),
        "2 settings cannot be used: LISTEN is missing; \
         POSTMARK_TOKEN is missing, though POSTMARK_TOKE is set"
    );
    let refused = faults(providers(), &[("MAIL_FROM", FROM)]);
    assert_eq!(refused, ["MAIL_THROUGH is missing"]);
}
