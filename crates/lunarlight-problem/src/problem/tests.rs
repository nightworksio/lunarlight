use std::error::Error as _;
use std::time::Duration;

use lunarlight_said::{List, Message, Said, Sentence};
use serde_json::json;

use super::*;
use crate::step::Came;
use crate::wire::{Rfc9457, Wire as _};

crate::codes! {
    index: "https://acme.example/errors",
    ACME_E0001 = {
        status: 409,
        title: "The order has already shipped",
        docs: "Return it instead.",
    },
    ACME_E0002 = {
        status: 503,
        severity: Critical,
        exit: 4,
        title: "The warehouse is closed",
        docs: "It opens at eight.",
    },
    TITLED = "ACME-3" {
        status: 409,
        title: "Shipped",
        title_id: "acme.title.shipped",
        docs: "Return it.",
    }
}

fn a_problem() -> Problem {
    Problem::new(
        ACME_E0001,
        "Order 7 shipped this morning.",
        "It can no longer be changed.",
        "Return it when it arrives.",
    )
}

#[test]
fn a_problem_carries_its_code_and_its_three_explanations() {
    let problem = a_problem();
    assert_eq!(problem.code(), ACME_E0001);
    assert_eq!(problem.kind(), "ACME_E0001");
    assert_eq!(problem.what(), "Order 7 shipped this morning.");
    assert_eq!(problem.means(), "It can no longer be changed.");
    assert_eq!(problem.todo(), "Return it when it arrives.");
    assert_eq!(problem.detail(), None);
    assert_eq!(problem.status(), 409);
    assert_eq!(problem.severity(), Severity::Error);
    assert_eq!(problem.exit(), 1);
    assert_eq!(problem.retry_after(), None);
    assert!(problem.cause().is_none());
    assert_eq!(
        problem.to_string(),
        "ACME_E0001: Order 7 shipped this morning."
    );
}

#[test]
fn an_error_s_problem_is_its_three_explanations_and_its_own_sentence() {
    let said = [
        "Order 7 shipped this morning.",
        "It can no longer be changed.",
        "Return it when it arrives.",
    ];
    let problem = Problem::of(ACME_E0001, said, &"carrier answered 200");
    assert_eq!(problem, a_problem().with_detail("carrier answered 200"));
}

#[test]
fn a_problem_s_document_is_its_serialisation_written_as_text() {
    let cause = Problem::new(ACME_E0002, "Closed \"now\".\n\u{1}", "m", "t")
        .with_retry_after(Duration::from_millis(1_500));
    let problem = a_problem()
        .with_detail("carrier answered 200")
        .caused_by(cause);
    let document = problem.document();
    assert_eq!(document, serde_json::to_string(&problem).unwrap());
    assert!(document.starts_with(r#"{"type":"https://acme.example/errors#acme_e0001","title":"#));
    assert!(document.contains(r#""detail":"Closed \"now\".\n\u0001","#));
    assert!(document.ends_with(r#""severity":"critical","retry_after":2}}"#));
    assert!(!document.contains("carrier answered"));
    assert_eq!(
        a_problem().document(),
        r#"{"type":"https://acme.example/errors#acme_e0001","title":"The order has already shipped","status":409,"detail":"Order 7 shipped this morning.","code":"ACME_E0001","means":"It can no longer be changed.","todo":"Return it when it arrives.","severity":"error"}"#
    );
}

#[test]
fn the_form_of_a_problem_document_names_its_media_type() {
    assert_eq!(Rfc9457.media(), "application/problem+json");
    assert_eq!(Rfc9457.document(&closed()), closed().document());
}

#[test]
fn a_problem_serialises_as_a_problem_document_without_its_detail() {
    let problem = a_problem().with_detail("carrier answered 200");
    assert_eq!(
        serde_json::to_value(&problem).unwrap(),
        json!({
            "type": "https://acme.example/errors#acme_e0001",
            "title": "The order has already shipped",
            "status": 409,
            "detail": "Order 7 shipped this morning.",
            "code": "ACME_E0001",
            "means": "It can no longer be changed.",
            "todo": "Return it when it arrives.",
            "severity": "error",
        })
    );
}

#[test]
fn a_credential_in_a_service_message_never_reaches_the_problem() {
    let value = ["abc", "123"].concat();
    let problem = a_problem().with_detail(&format!(
        "could not apply:\n  ACME_API_KEY: {value}\n  retries: 3"
    ));
    assert_eq!(
        problem.detail(),
        Some("could not apply:\n  ACME_API_KEY: [REDACTED]\n  retries: 3")
    );
    assert!(!format!("{problem:?}").contains(&value));
}

#[test]
fn detail_that_carries_no_credential_is_untouched() {
    // Detail that withheld everything would be detail that says nothing.
    let said = "connection refused (os error 61)";
    assert_eq!(a_problem().with_detail(said).detail(), Some(said));
}

#[test]
fn a_typed_error_becomes_a_problem_under_the_code_it_is_given() {
    struct Shipped;
    impl Explain for Shipped {
        fn explain(&self, code: Code) -> Problem {
            Problem::new(code, "what", "means", "todo")
        }
    }
    let problem = Shipped.explain(ACME_E0001);
    assert_eq!(problem.code(), ACME_E0001);
    assert_eq!(problem.what(), "what");
}

fn closed() -> Problem {
    Problem::new(
        ACME_E0002,
        "The warehouse is closed.",
        "Nothing ships today.",
        "Order again tomorrow.",
    )
}

#[test]
fn a_problem_matters_and_exits_as_its_code_is_declared() {
    let problem = closed();
    assert_eq!(problem.severity(), Severity::Critical);
    assert_eq!(problem.exit(), 4);
    assert_eq!(
        serde_json::to_value(&problem).unwrap()["severity"],
        "critical"
    );
}

#[test]
fn a_wait_is_carried_in_whole_seconds_a_part_of_one_rounded_up() {
    for (wait, said) in [
        (Duration::ZERO, 0),
        (Duration::from_secs(30), 30),
        (Duration::from_millis(1), 1),
        (Duration::from_millis(30_001), 31),
        (Duration::MAX, u64::MAX),
    ] {
        let problem = closed().with_retry_after(wait);
        assert_eq!(
            problem.retry_after(),
            Some(Duration::from_secs(said)),
            "{wait:?}"
        );
        assert_eq!(serde_json::to_value(&problem).unwrap()["retry_after"], said);
    }
}

#[test]
fn a_problem_says_what_caused_it_and_its_cause_is_its_source() {
    let problem = a_problem().with_detail("carrier answered 200").caused_by(
        closed()
            .with_detail("ACME_API_KEY=abc123")
            .with_retry_after(Duration::from_secs(60)),
    );
    let cause = problem.cause().unwrap();
    assert_eq!(cause.code(), ACME_E0002);
    assert_eq!(cause.detail(), Some("ACME_API_KEY= [REDACTED]"));
    let source = problem.source().unwrap();
    assert_eq!(source.to_string(), "ACME_E0002: The warehouse is closed.");
    assert!(source.source().is_none());
    assert_eq!(
        serde_json::to_value(&problem).unwrap(),
        json!({
            "type": "https://acme.example/errors#acme_e0001",
            "title": "The order has already shipped",
            "status": 409,
            "detail": "Order 7 shipped this morning.",
            "code": "ACME_E0001",
            "means": "It can no longer be changed.",
            "todo": "Return it when it arrives.",
            "severity": "error",
            "cause": {
                "type": "https://acme.example/errors#acme_e0002",
                "title": "The warehouse is closed",
                "status": 503,
                "detail": "The warehouse is closed.",
                "code": "ACME_E0002",
                "means": "Nothing ships today.",
                "todo": "Order again tomorrow.",
                "severity": "critical",
                "retry_after": 60,
            },
        })
    );
}

#[test]
fn an_extension_member_is_written_after_the_document_s_own_as_it_was_given() {
    let cause = closed().with_member("opens", "\"08:00\"").unwrap();
    let problem = a_problem()
        .with_member("errors", " [{\"pointer\" : \"/name\"}]\n")
        .unwrap()
        .with_retry_after(Duration::from_secs(2))
        .caused_by(cause)
        .with_member("cut", "false")
        .unwrap();
    let members: Vec<(&str, &str)> = problem.members().collect();
    assert_eq!(
        members,
        [("errors", "[{\"pointer\" : \"/name\"}]"), ("cut", "false")]
    );
    let document = problem.document();
    assert!(document.ends_with(
        r#""severity":"critical","opens":"08:00"},"errors":[{"pointer" : "/name"}],"cut":false}"#
    ));
    assert_eq!(
        serde_json::to_value(&problem).unwrap()["errors"],
        json!([{ "pointer": "/name" }])
    );
    assert_eq!(a_problem().members().count(), 0);
    assert_ne!(problem, a_problem());
}

#[test]
fn two_problems_are_the_same_where_each_member_s_name_and_value_are() {
    let with = |name: &str, value: &str| a_problem().with_member(name, value).unwrap();
    assert_eq!(with("at", "1"), with("at", " 1 "));
    assert_ne!(with("at", "1"), with("at", "2"));
    assert_ne!(with("at", "1"), with("on", "1"));
    assert_ne!(
        with("at", "1"),
        with("at", "1").with_member("on", "1").unwrap()
    );
}

#[test]
fn a_member_a_problem_does_not_take_is_refused_by_its_reason() {
    let refused = |name: &str, value: &str| {
        let refused = a_problem().with_member(name, value).unwrap_err();
        refused.kind()
    };
    assert_eq!(refused("detail", "1"), "reserved");
    assert_eq!(refused("1st", "1"), "name");
    assert_eq!(refused("errors", "{"), "json");
    let twice = a_problem().with_member("errors", "1").unwrap();
    assert_eq!(
        twice.with_member("errors", "2").unwrap_err(),
        crate::MemberError::Repeated
    );
}

#[test]
fn a_member_refused_in_place_leaves_the_problem_as_it_was() {
    let mut problem = a_problem();
    assert_eq!(
        problem.try_member("errors", "{"),
        Err(crate::MemberError::Json)
    );
    assert_eq!(problem, a_problem());
    assert_eq!(problem.try_member("errors", "[1]"), Ok(()));
    let taken = problem.clone();
    assert_eq!(
        problem.try_member("errors", "[2]"),
        Err(crate::MemberError::Repeated)
    );
    assert_eq!(problem, taken);
    assert_eq!(problem.try_member("cut", "false"), Ok(()));
    let members: Vec<(&str, &str)> = problem.members().collect();
    assert_eq!(members, [("errors", "[1]"), ("cut", "false")]);
    assert_eq!(
        problem,
        a_problem()
            .with_member("errors", "[1]")
            .and_then(|problem| problem.with_member("cut", "false"))
            .unwrap()
    );
}

#[test]
fn each_of_the_three_texts_has_its_credential_withheld() {
    let said = "the relay answered: Authorization: Bearer hunter2-hunter2";
    let problem = Problem::new(ACME_E0001, said, said, said);
    for text in [problem.what(), problem.means(), problem.todo()] {
        assert!(!text.contains("hunter2"), "{text}");
        assert!(text.starts_with("the relay answered: "), "{text}");
    }
    assert!(!problem.to_string().contains("hunter2"));
    assert!(!problem.document().contains("hunter2"));
    let plain = Problem::new(ACME_E0001, "The order was sent.", "m", "t");
    assert_eq!(plain.what(), "The order was sent.");
}

#[test]
fn a_problem_shows_a_member_s_name_and_prints_none_of_it() {
    let problem = a_problem().with_member("token", "\"hunter2\"").unwrap();
    let shown = format!("{problem:?}");
    assert!(shown.contains(r#"members: ["token"]"#), "{shown}");
    assert!(!shown.contains("hunter2"));
    assert!(!problem.to_string().contains("token"));
    assert!(problem.document().ends_with(r#","token":"hunter2"}"#));
}

fn a_problem_of_messages() -> Problem {
    let what =
        Sentence::new("acme.shipped.what", "Order 7 shipped.".to_owned()).public("order", "7");
    let means = Sentence::plain("acme.shipped.means", "It cannot be changed.");
    let todo = Sentence::plain("acme.shipped.todo", "Return it.");
    Problem::saying(ACME_E0001, &what, &means, &todo)
}

#[test]
fn a_problem_of_messages_says_their_english_and_keeps_what_they_say() {
    let problem = a_problem_of_messages();
    let sentences = [problem.what(), problem.means(), problem.todo()];
    assert_eq!(
        sentences,
        ["Order 7 shipped.", "It cannot be changed.", "Return it."]
    );
    let said = problem.said().unwrap();
    let ids = [said.what(), said.means(), said.todo()].map(Said::id);
    assert_eq!(
        ids,
        [
            "acme.shipped.what",
            "acme.shipped.means",
            "acme.shipped.todo"
        ]
    );
    assert_eq!(
        serde_json::to_string(said).unwrap(),
        concat!(
            r#"{"detail":{"id":"acme.shipped.what","arguments":{"order":"7"}},"#,
            r#""means":{"id":"acme.shipped.means","arguments":{}},"#,
            r#""todo":{"id":"acme.shipped.todo","arguments":{}}}"#
        )
    );
    assert_eq!(a_problem().said(), None);
    assert_ne!(
        problem,
        Problem::new(
            ACME_E0001,
            "Order 7 shipped.",
            "It cannot be changed.",
            "Return it."
        )
    );
}

#[test]
fn what_a_problem_says_is_in_its_document_between_its_wait_and_its_cause() {
    let problem = a_problem_of_messages()
        .with_member("cut", "false")
        .unwrap()
        .with_retry_after(Duration::from_secs(2))
        .caused_by(closed());
    let document = problem.document();
    let said = concat!(
        r#""retry_after":2,"message":{"#,
        r#""detail":{"id":"acme.shipped.what","arguments":{"order":"7"}},"#,
        r#""means":{"id":"acme.shipped.means","arguments":{}},"#,
        r#""todo":{"id":"acme.shipped.todo","arguments":{}}},"cause":{"#,
    );
    assert!(document.contains(said), "{document}");
    assert!(document.ends_with(r#"},"cut":false}"#), "{document}");
}

#[test]
fn a_detail_that_is_a_message_keeps_what_it_says_and_is_in_no_document() {
    let detail = Message::new(
        "acme.carrier",
        "the carrier said password=hunter2".to_owned(),
    )
    .private("said", "password=hunter2");
    let problem = a_problem().detailed(&detail);
    assert!(!problem.to_string().contains("carrier"));
    assert_eq!(
        problem.detail(),
        Some(
            lunarlight_secret::withheld::withheld_text("the carrier said password=hunter2")
                .as_str()
        )
    );
    assert_eq!(problem.detail_said().map(Said::id), Some("acme.carrier"));
    assert_eq!(problem.document(), a_problem().document());
    assert!(!format!("{problem:?}").contains("hunter2"));
    // Another detail in its place takes what the first said with it.
    let other = a_problem_of_messages()
        .detailed(&detail)
        .with_detail("other");
    assert_eq!((other.detail(), other.detail_said()), (Some("other"), None));
    assert!(other.said().is_some());
    assert_eq!(a_problem().detail_said(), None);
}

/// A credential another system repeats is in the arguments of a message too,
/// from which each other language is written.
#[test]
fn a_credential_in_a_message_is_in_no_language() {
    let value = ["abcdef", "1234", "567890"].concat();
    let address = format!("https://ana:{value}@indexer.example/api");
    let tried = ["https://one.example/a".to_owned(), address.clone()];
    let within =
        Sentence::new("acme.refused", format!("{address} refused")).public("address", &*address);
    let sentences = [
        Sentence::new("acme.text", format!("{address} refused")).public("address", &*address),
        Sentence::new("acme.list", format!("tried {}", List::of(&tried)))
            .public("tried", List::of(&tried)),
        Sentence::new("acme.nested", format!("not sent: {address} refused"))
            .public("because", &within),
        Sentence::new("acme.two", format!("worker refused: api_key={value}"))
            .public("name", "api_key")
            .public("value", &*value),
    ];
    let dutch = |said: &Said<'_>| Some(format!("in het Nederlands: {}", said.json()));
    for sentence in &sentences {
        let problem = Problem::saying(ACME_E0001, sentence, sentence, sentence)
            .or_try(Remedy::saying(sentence))
            .with_steps([Step::saying(sentence, Came::Failed)])
            .detailed(sentence)
            .caused_by(Problem::saying(ACME_E0001, sentence, sentence, sentence));
        let told = problem.translated(&dutch).unwrap();
        assert!(told.what().starts_with("in het Nederlands: "));
        for problem in [&problem, &told] {
            let detail = problem.detail_said().unwrap();
            for shown in [
                problem.document(),
                format!("{problem:?}"),
                format!("{detail:?} {}", detail.json()),
                problem.detail().unwrap().to_owned(),
            ] {
                assert!(!shown.contains(&value), "{shown}");
            }
        }
    }
}

#[test]
fn a_problem_is_put_into_other_words_whole_or_not_at_all() {
    let say = |said: &Said<'_>| Some(format!("<{}>", said.id()));
    let problem = a_problem_of_messages()
        .with_detail("carrier")
        .with_retry_after(Duration::from_secs(2));
    let other = problem.translated(&say).unwrap();
    let texts = [other.what(), other.means(), other.todo()];
    assert_eq!(
        texts,
        [
            "<acme.shipped.what>",
            "<acme.shipped.means>",
            "<acme.shipped.todo>"
        ]
    );
    assert_eq!(
        (other.said(), other.detail()),
        (problem.said(), Some("carrier"))
    );
    assert_eq!(other.retry_after(), problem.retry_after());
    for missing in [
        "acme.shipped.what",
        "acme.shipped.means",
        "acme.shipped.todo",
    ] {
        let most = |said: &Said<'_>| (said.id() != missing).then(String::new);
        assert_eq!(problem.translated(&most), None, "{missing}");
    }
    assert_eq!(a_problem().translated(&say), None);
}

#[test]
fn a_problem_is_told_with_what_led_to_it_or_not_at_all() {
    let say = |said: &Said<'_>| Some(format!("<{}>", said.id()));
    let both = a_problem_of_messages().caused_by(a_problem_of_messages());
    let both = both.translated(&say).unwrap();
    assert_eq!(both.cause().map(Problem::what), Some("<acme.shipped.what>"));
    let one = a_problem_of_messages().caused_by(a_problem());
    assert_eq!(one.translated(&say), None);
}

#[test]
fn a_title_is_told_where_its_code_names_its_message() {
    let plain = Sentence::plain("acme.a", "a");
    let titled = || Problem::saying(TITLED, &plain, &plain, &plain);
    assert_eq!(titled().title(), "Shipped");
    let say = |said: &Said<'_>| Some(format!("<{}>", said.id()));
    let told = titled().translated(&say).unwrap();
    assert_eq!(told.title(), "<acme.title.shipped>");
    let document = told.document();
    assert!(
        document.contains(r#""title":"<acme.title.shipped>""#),
        "{document}"
    );
    let ids = r#""message":{"title":{"id":"acme.title.shipped","arguments":{}},"detail":"#;
    assert!(document.contains(ids), "{document}");
    let most = |said: &Said<'_>| (said.id() != "acme.title.shipped").then(String::new);
    assert_eq!(titled().translated(&most), None);
    // Said whole where each title is a message, those that led to it too.
    let untitled = a_problem_of_messages;
    assert_eq!(
        untitled().translated(&say).unwrap().title(),
        "The order has already shipped"
    );
    for (problem, whole) in [
        (titled(), true),
        (untitled(), false),
        (Problem::new(TITLED, "a", "b", "c"), false),
        (titled().caused_by(titled()), true),
        (titled().caused_by(untitled()), false),
    ] {
        assert_eq!(problem.is_told_whole(), whole, "{problem:?}");
    }
}

#[test]
fn nothing_is_said_of_a_place_a_detail_or_a_word_that_is_empty() {
    let empty = a_problem().with_detail("").marking_detail().todo_at("");
    assert_eq!((empty.detail(), empty.marks_detail()), (None, false));
    assert_eq!(empty.document(), a_problem().document());
    assert_eq!(Remedy::new("a").at("").place(), None);
    assert_eq!(Step::new("a", Came::Done).because("").reason(), None);
    assert_eq!(a_problem().with_detail("a").with_detail("").detail(), None);
}

#[test]
fn a_problem_says_each_thing_to_do_the_most_likely_first() {
    let problem = a_problem();
    let first = Remedy::new(problem.todo());
    assert_eq!(problem.remedies(), std::slice::from_ref(&first));
    let other = Remedy::new("Call the carrier.").at("/carrier");
    let last = Remedy::new("Wait.");
    let problem = problem.or_try(other.clone()).or_try(last.clone());
    assert_eq!(problem.remedies(), [first.clone(), other.clone(), last]);
    assert_eq!(
        (other.action(), other.place()),
        ("Call the carrier.", Some("/carrier"))
    );
    assert_eq!((first.place(), first.said()), (None, None));
    let placed = a_problem_of_messages().todo_at("/orders/7").remedies();
    assert_eq!(placed[0].place(), Some("/orders/7"));
    assert_eq!(placed[0].said().map(Said::id), Some("acme.shipped.todo"));
}

#[test]
fn a_problem_is_the_reader_s_to_act_on_until_it_is_said_to_stand_elsewhere() {
    assert_eq!(a_problem().state(), State::Actionable);
    assert_eq!(
        a_problem().or_try(Remedy::new("a")).state(),
        State::Actionable
    );
    let suppressed = a_problem().in_state(State::Suppressed);
    assert_eq!(suppressed.state(), State::Suppressed);
    assert_eq!(State::Suppressed.to_string(), "suppressed");
}

#[test]
fn a_problem_holds_what_each_step_of_the_work_came_to() {
    assert_eq!(a_problem().steps(), []);
    let charge = Step::new("charge", Came::Done).lasting();
    let label = Step::new("label", Came::Failed).because("unreachable");
    let problem = a_problem().with_steps([label.clone()]);
    let problem = problem.with_steps([charge.clone(), label.clone()]);
    assert_eq!(problem.steps(), [charge.clone(), label.clone()]);
    assert_eq!((charge.name(), charge.came()), ("charge", Came::Done));
    assert_eq!((charge.reason(), charge.lasts()), (None, true));
    assert_eq!(
        (label.reason(), label.lasts()),
        (Some("unreachable"), false)
    );
    assert_eq!(Came::NotReached.to_string(), "not_reached");
}

#[test]
fn a_detail_is_marked_where_there_is_one_and_it_was_asked() {
    let detailed = a_problem().with_detail("token=hunter2");
    assert!(!detailed.marks_detail());
    assert!(!a_problem().marking_detail().marks_detail());
    let marked = detailed.marking_detail();
    assert!(marked.marks_detail());
    let document = marked.document();
    assert!(
        document.ends_with(r#","detail_withheld":true}"#),
        "{document}"
    );
    assert!(!document.contains("token"), "{document}");
}

/// A problem whose other remedy and one of whose steps are messages too.
fn a_problem_of_more_messages() -> Problem {
    let call = Sentence::plain("acme.call", "Call the carrier.");
    let label = Sentence::plain("acme.label", "The label");
    a_problem_of_messages()
        .todo_at("/orders/7")
        .or_try(Remedy::saying(&call).at("/carrier"))
        .with_steps([
            Step::new("charge", Came::Done),
            Step::saying(&label, Came::Failed).because("late").lasting(),
        ])
}

#[test]
fn a_remedy_and_a_step_that_are_messages_say_so_in_the_document() {
    let document = a_problem_of_more_messages().document();
    let said = concat!(
        r#""remedies":[{"action":"Return it.","place":"/orders/7","#,
        r#""message":{"action":{"id":"acme.shipped.todo","arguments":{}}}},"#,
        r#"{"action":"Call the carrier.","place":"/carrier","#,
        r#""message":{"action":{"id":"acme.call","arguments":{}}}}],"#,
        r#""steps":[{"name":"charge","came":"done"},"#,
        r#"{"name":"The label","came":"failed","because":"late","lasting":true,"#,
        r#""message":{"name":{"id":"acme.label","arguments":{}}}}],"message":{"#,
    );
    assert!(document.contains(said), "{document}");
}

#[test]
fn each_remedy_and_each_step_is_in_the_words_of_the_whole() {
    let problem = a_problem_of_more_messages();
    let other = problem
        .translated(&|said| Some(format!("<{}>", said.id())))
        .unwrap();
    let remedies = other.remedies();
    let actions: Vec<&str> = remedies.iter().map(Remedy::action).collect();
    assert_eq!(actions, ["<acme.shipped.todo>", "<acme.call>"]);
    let places: Vec<_> = remedies.iter().map(Remedy::place).collect();
    assert_eq!(places, [Some("/orders/7"), Some("/carrier")]);
    let steps: Vec<&str> = other.steps().iter().map(Step::name).collect();
    assert_eq!(steps, ["charge", "<acme.label>"]);
    assert_eq!(other.steps()[1].reason(), Some("late"));
    assert_eq!(other.steps()[1].said(), problem.steps()[1].said());
    for missing in ["acme.call", "acme.label"] {
        let most = |said: &Said<'_>| (said.id() != missing).then(String::new);
        assert_eq!(problem.translated(&most), None, "{missing}");
    }
    let plain = a_problem_of_messages().or_try(Remedy::new("Wait."));
    assert_eq!(plain.translated(&|_| Some(String::new())), None);
}
