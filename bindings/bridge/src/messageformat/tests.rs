use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{self, asked};

fn read_json(text: &str) -> Json {
    serde_json::from_str(text).unwrap()
}

/// What `step` is done with, read as JSON.
fn done(step: Step<String>) -> Result<Json, Failure> {
    testing::done(step).map(|text| read_json(&text))
}

#[test]
fn a_message_is_read_in_either_syntax_and_refused_with_every_error() {
    assert!(Message::parse("Hello {$name}", "mf2").is_ok());
    assert!(Message::parse("Hello {name}", "mf1").is_ok());
    let refused = Message::parse("{{x", "mf2").unwrap_err();
    assert_eq!(refused.kind, "syntax_error");
    let errors = refused.detail["errors"].as_array().unwrap();
    assert_ne!(errors.len(), 0);
    assert_eq!(errors[0]["kind"], "syntax_error");
    assert!(errors[0]["start"].is_u64() && errors[0]["end"].is_u64());
    let later = Message::parse("a\n}", "mf2").unwrap_err();
    assert_eq!(
        later.detail["errors"][0],
        json!({ "kind": "syntax_error", "line": 2, "start": 2, "end": 3 })
    );
    let other = Message::parse("x", "mf3").unwrap_err();
    assert_eq!(
        (other.kind, other.message.as_str()),
        ("request", "mf3 is no syntax; it is mf1 or mf2")
    );
}

#[test]
fn a_number_is_written_as_the_engine_writes_it() {
    assert_eq!(number("1e3").as_deref(), Ok("1000"));
    assert_eq!(number("1.0").as_deref(), Ok("1.0"));
    assert_eq!(number("01").unwrap_err().kind, "not_a_number");
}

#[test]
fn the_kinds_a_function_answers_with_are_told() {
    assert!(is_function_error("bad_operand"));
    assert!(!is_function_error("syntax_error"));
    assert!(!is_function_error("wrong"));
}

#[test]
fn a_message_says_its_arguments_and_what_to_look_at() {
    let message = Message::parse(
        ".input {$count :number}\n{{{$count} files of {$name}}}",
        "mf2",
    )
    .unwrap();
    let arguments = read_json(&message.arguments());
    assert_eq!(arguments["count"]["kinds"], json!(["number"]));
    assert!(arguments["name"].is_object());
    let checked = read_json(&message.check("en").unwrap());
    assert!(checked.is_array());
    assert_eq!(message.check("not a tag").unwrap_err().kind, "malformed");
    let source = Message::parse("{{{$count} files of {$name} and {$more}}}", "mf2").unwrap();
    let compared = read_json(&message.compare(&source));
    let kinds: Vec<&str> = compared
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["kind"].as_str().unwrap())
        .collect();
    assert!(!kinds.is_empty(), "{compared}");
    assert!(compared[0]["name"].is_string() || compared[0]["name"].is_null());
}

#[test]
fn a_message_is_written_with_its_arguments() {
    let message = Message::parse("Hi {$name}, {$names} and {$n}", "mf2").unwrap();
    let request = json!({
        "locale": "en",
        "isolate": false,
        "arguments": { "name": "Ada", "names": ["a", "b"], "n": { "number": "1.50" } },
    });
    let written = done(message.format(&request.to_string())).unwrap();
    assert_eq!(written["errors"], json!([]));
    assert!(written["text"].as_str().unwrap().starts_with("Hi Ada, "));
    assert_eq!(written["parts"][0], "Hi ");
    assert_eq!(written["parts"][1]["value"], "Ada");
    let numbered = json!({ "locale": "en", "isolate": false, "arguments": { "name": "x", "names": [], "n": 3 } });
    assert!(done(message.format(&numbered.to_string())).is_ok());
    let isolated = json!({ "locale": "en", "arguments": { "name": "Ada", "names": [], "n": 1 } });
    let isolated = done(message.format(&isolated.to_string())).unwrap();
    assert_eq!(isolated["parts"][1]["isolate"], "\u{2068}");
}

#[test]
fn what_cannot_be_written_is_refused_by_its_kind() {
    let message = Message::parse("{$n}", "mf2").unwrap();
    let refused = |request: Json| done(message.format(&request.to_string())).unwrap_err().kind;
    assert_eq!(refused(json!({ "locale": "en", "more": 1 })), "request");
    assert_eq!(refused(json!({ "locale": "e n" })), "malformed");
    assert_eq!(
        refused(json!({ "locale": "en", "arguments": { "n": { "number": "x" } } })),
        "not_a_number"
    );
    assert_eq!(
        refused(json!({ "locale": "en", "arguments": { "n": true } })),
        "request"
    );
    let missing = done(message.format(r#"{ "locale": "en" }"#)).unwrap();
    assert_eq!(missing["errors"][0]["kind"], "unresolved_variable");
    assert!(
        missing["parts"]
            .as_array()
            .unwrap()
            .contains(&json!({ "fallback": "$n" }))
    );
}

/// A request that names the function `shop:price`.
fn priced(message: &Message) -> Step<String> {
    let request = json!({
        "locale": "nl",
        "isolate": false,
        "arguments": { "n": 2 },
        "functions": ["shop:price"],
    });
    message.format(&request.to_string())
}

#[test]
fn an_applications_function_is_asked_through_the_question_loop() {
    let message = Message::parse("{$n :shop:price currency=EUR} {$n :shop:price}", "mf2").unwrap();
    let task = asked(priced(&message));
    let question = read_json(task.question());
    assert_eq!(question["port"], "functions");
    assert_eq!(question["call"], "format");
    assert_eq!(question["name"], "shop:price");
    assert_eq!(question["locale"], "nl");
    assert_eq!(
        question["options"],
        json!({ "currency": { "value": "EUR", "options": {} } })
    );
    assert_eq!(question["variable"], json!([]));
    assert_eq!(
        question["operand"],
        json!({ "value": { "number": "2" }, "options": {} })
    );
    let answer = json!({ "ok": {
        "value": { "number": "2" },
        "text": "€ 2,00",
        "options": { "currency": { "value": "EUR" } },
        "selects": false,
        "direction": "ltr",
        "errors": [],
    } });
    // The second call is another question, asked once the first is answered.
    let task = asked(task.answer(&answer.to_string()));
    let second = read_json(task.question());
    assert_eq!(second["options"], json!({}));
    let written = done(task.answer(r#"{ "error": "bad_option" }"#)).unwrap();
    assert_eq!(written["parts"][0]["value"], "€ 2,00");
    assert_eq!(written["parts"][0]["direction"], "ltr");
    assert_eq!(written["errors"][0]["kind"], "bad_option");
}

#[test]
fn a_function_answers_with_text_alone_for_a_value_that_selects_nothing() {
    let message = Message::parse("{$n :shop:price}", "mf2").unwrap();
    let written = done(asked(priced(&message)).answer(r#"{ "ok": "€ 2,00" }"#)).unwrap();
    assert_eq!(written["text"], "€ 2,00");
    assert_eq!(written["errors"], json!([]));
}

#[test]
fn a_value_that_selects_is_asked_of_with_the_keys_of_its_variants() {
    let text = ".local $g = {$n :shop:gender} .match $g f {{she}} m {{he}} * {{they}}";
    let message = Message::parse(text, "mf2").unwrap();
    let request =
        json!({ "locale": "en", "arguments": { "n": "a" }, "functions": ["shop:gender"] });
    let format = |answer: Json| {
        let task = asked(message.format(&request.to_string()));
        let resolved = json!({ "ok": { "value": "a", "text": "a", "selects": true } });
        let task = asked(task.answer(&resolved.to_string()));
        let question = read_json(task.question());
        assert_eq!(question["call"], "select");
        assert_eq!(question["name"], "shop:gender");
        assert_eq!(question["value"], json!({ "value": "a", "options": {} }));
        assert_eq!(question["keys"], json!(["f", "m"]));
        assert_eq!(question["locale"], "en");
        done(task.answer(&answer.to_string())).unwrap()
    };
    let chosen = format(json!({ "ok": { "matches": ["m", "f"] } }));
    assert_eq!(
        (&chosen["text"], &chosen["errors"]),
        (&json!("he"), &json!([]))
    );
    let bad = format(json!({ "ok": { "matches": [], "bad": ["f"] } }));
    assert_eq!(bad["text"], "they");
    assert_eq!(bad["errors"][0]["kind"], "bad_variant_key");
    let refused = format(json!({ "error": "bad_selector" }));
    assert_eq!(refused["text"], "they");
    assert_eq!(refused["errors"][0]["kind"], "bad_selector");
    let task = asked(message.format(&request.to_string()));
    let resolved = json!({ "ok": { "value": "a", "text": "a", "selects": true } });
    let task = asked(task.answer(&resolved.to_string()));
    let unread = done(task.answer(r#"{ "ok": { "bad": [] } }"#)).unwrap_err();
    assert_eq!(
        (unread.kind, unread.message.as_str()),
        (
            "request",
            "a function selects with the keys it matches and those it finds bad"
        )
    );
}

#[test]
fn a_function_the_host_did_not_name_is_unknown_and_never_asked() {
    let unasked = Message::parse("{$n :shop:other}", "mf2").unwrap();
    let written = done(priced(&unasked)).unwrap();
    assert_eq!(written["errors"][0]["kind"], "unknown_function");
    let message = Message::parse("{$n :number} {$n :shop:other}", "mf2").unwrap();
    let every = json!({ "locale": "en", "arguments": { "n": 1 }, "functions": true });
    let refused = done(message.format(&every.to_string())).unwrap_err();
    assert_eq!(refused.kind, "request");
}

#[test]
fn an_answer_the_bridge_cannot_read_is_the_hosts_mistake() {
    let message = Message::parse("{$n :shop:price}", "mf2").unwrap();
    for answer in [
        json!({ "ok": null }),
        json!({ "ok": { "text": "x" } }),
        json!({ "ok": { "value": "x" } }),
        json!({ "ok": { "value": "x", "text": { "error": "nothing" } } }),
        json!({ "ok": { "value": "x", "text": { "error": "bad_option", "more": 1 } } }),
        json!({ "ok": { "value": "x", "text": "x", "direction": "up" } }),
        json!({ "ok": { "value": "x", "text": "x", "errors": ["late"] } }),
        json!({ "ok": { "value": "x", "text": "x", "options": { "k": "v" } } }),
        json!({ "ok": { "value": "x", "text": "x", "options": { "k": { "value": { "number": "x" } } } } }),
        json!({ "ok": { "value": { "number": "one" }, "text": "x" } }),
        json!({ "error": "syntax_error" }),
        json!({ "error": "unknown_function" }),
    ] {
        let failure = done(asked(priced(&message)).answer(&answer.to_string())).unwrap_err();
        assert!(
            ["request", "not_a_number"].contains(&failure.kind),
            "{answer}: {failure}"
        );
    }
    let said = |answer: Json| {
        done(asked(priced(&message)).answer(&answer.to_string()))
            .unwrap_err()
            .message
    };
    assert_eq!(
        said(json!({ "ok": { "value": "x", "text": "x", "direction": "up" } })),
        "up is no direction; it is ltr or rtl"
    );
    assert_eq!(
        said(json!({ "ok": { "value": "x" } })),
        "a function resolves to text, or to a value with its text or the error that stops it"
    );
    assert_eq!(
        said(json!({ "error": "syntax_error" })),
        "syntax_error is no kind of error a function gives"
    );
    // The value is read last: a kind of error that is none is refused before
    // a number that is none.
    let late = json!({ "ok": {
        "value": { "number": "x" }, "text": "x", "errors": ["late"]
    } });
    assert_eq!(said(late), "late is no kind of error a function gives");
    let resolved = json!({ "ok": {
        "value": ["a"], "text": { "error": "bad_operand" }, "selects": true, "errors": ["bad_option"]
    } });
    let written = done(asked(priced(&message)).answer(&resolved.to_string())).unwrap();
    let kinds: Vec<&str> = written["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|error| error["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["bad_operand", "bad_option"]);
}

#[test]
fn a_value_is_handed_to_a_function_as_it_was_resolved() {
    let resolved = Resolved {
        value: Value::Text("a".to_owned()),
        options: BTreeMap::from([("k".to_owned(), Input::new(Value::Number(Number::from(2))))]),
        text: Err(FunctionErrorKind::BadOperand),
        direction: Some(Direction::Rtl),
        selects: true,
        errors: vec![FunctionErrorKind::BadOption],
    };
    let given = Input {
        value: resolved.value.clone(),
        options: resolved.options.clone(),
    };
    assert_eq!(
        input(&given),
        json!({ "value": "a", "options": { "k": { "value": { "number": "2" }, "options": {} } } })
    );
    let answered = json!({
        "value": "a", "options": { "k": { "value": { "number": "2" } } },
        "text": { "error": "bad_operand" }, "direction": "rtl", "selects": true,
        "errors": ["bad_option"],
    });
    assert_eq!(read_resolved(&answered), Ok(resolved));
    let list = Input::new(Value::List(vec!["a".to_owned()]));
    assert_eq!(input(&list)["value"], json!(["a"]));
}

#[test]
fn markup_is_written_with_its_options_and_its_id() {
    let message = Message::parse("{#b u:id=x k=v}x{/b}{#i/}", "mf2").unwrap();
    let written = done(message.format(r#"{ "locale": "en" }"#)).unwrap();
    assert_eq!(
        written["parts"],
        json!([
            { "open": "b", "id": "x", "options": { "k": "v" } },
            "x",
            { "close": "b" },
            { "standalone": "i" },
        ])
    );
    assert_eq!(written["text"], "x");
}

#[test]
fn a_locale_counts_and_orders_by_its_plural_rules() {
    let cardinal = PluralRules::cardinal("en").unwrap();
    assert_eq!(cardinal.category("1"), Ok("one"));
    assert_eq!(cardinal.category("1.0"), Ok("other"));
    assert_eq!(cardinal.category("x").unwrap_err().kind, "not_a_number");
    let ordinal = PluralRules::ordinal("en").unwrap();
    assert_eq!(ordinal.category("2"), Ok("two"));
    let categories = read_json(&cardinal.categories());
    assert!(categories["one"].is_string() && categories["other"].is_string());
    let samples = read_json(&PluralRules::cardinal("ru").unwrap().samples());
    assert_eq!(samples["few"]["integers"][0], "2~4");
    assert_eq!(samples["one"]["integers"][1], "21");
    assert_eq!(samples["one"]["more_integers"], true);
    assert_eq!(samples["one"]["decimals"], json!([]));
    assert_eq!(samples["one"]["more_decimals"], false);
    assert_eq!(PluralRules::cardinal("-").unwrap_err().kind, "malformed");
    assert_eq!(PluralRules::ordinal("-").unwrap_err().kind, "malformed");
}

#[test]
fn a_plural_forms_header_is_read_evaluated_and_held_against_cldr() {
    let forms = PluralForms::parse("nplurals=2; plural=n != 1;").unwrap();
    assert_eq!(forms.nplurals(), 2);
    assert_eq!(forms.written(), "nplurals=2; plural=n != 1;");
    assert_eq!(forms.evaluate("1").as_deref(), Ok("0"));
    assert_eq!(forms.form("5"), Ok(1));
    let refused = forms.evaluate("+1").unwrap_err();
    assert_eq!(refused.kind, "not_a_count");
    assert_eq!(
        refused.message,
        r#""+1" is no count: a count is a whole number from 0 to 18446744073709551615, in decimal"#
    );
    assert_eq!(forms.form("x").unwrap_err().kind, "not_a_count");
    let divided = PluralForms::parse("nplurals=2; plural=n / 0;").unwrap();
    assert_eq!(divided.evaluate("1").unwrap_err().kind, "division_by_zero");
    let mapped = read_json(&forms.categories("en").unwrap());
    assert_eq!(mapped["forms"], json!([["one"], ["other"]]));
    assert_eq!(mapped["names"], json!(["one", "other"]));
    assert_eq!(mapped["agrees"], true);
    assert_eq!(forms.categories("-").unwrap_err().kind, "malformed");
    let unreadable = PluralForms::parse("nplurals=9; plural=0;").unwrap_err();
    assert_eq!(unreadable.kind, "forms_out_of_range");
    assert_eq!(
        unreadable.detail["errors"][0],
        json!({ "kind": "forms_out_of_range", "line": 1, "start": 9, "end": 10 })
    );
    let later = PluralForms::from_header("A: b\nPlural-Forms: nplurals=9; plural=0;").unwrap_err();
    assert_eq!(
        later.detail["errors"][0],
        json!({ "kind": "forms_out_of_range", "line": 2, "start": 28, "end": 29 })
    );
    let header = "Language: en\nPlural-Forms: nplurals=1; plural=0;\n";
    assert_eq!(
        PluralForms::from_header(header)
            .unwrap()
            .unwrap()
            .nplurals(),
        1
    );
    assert!(
        PluralForms::from_header("Language: en\n")
            .unwrap()
            .is_none()
    );
    assert!(PluralForms::from_header("Plural-Forms: x\n").is_err());
}

#[test]
fn every_finding_of_a_header_says_what_it_is_about() {
    let all = [
        FormFinding::Unevaluable {
            count: 3,
            error: lunarlight_messageformat::PluralForms::parse("nplurals=1; plural=n / 0;")
                .unwrap()
                .evaluate(1)
                .unwrap_err(),
        },
        FormFinding::OutOfRange { count: 4, value: 9 },
        FormFinding::UnusedForm { form: 1 },
        FormFinding::SharedForm {
            form: 0,
            categories: vec![Category::One, Category::Other],
        },
        FormFinding::SplitCategory {
            category: Category::Other,
            forms: vec![0, 1],
        },
    ];
    let written: Vec<Json> = all.iter().map(form_finding).collect();
    assert_eq!(
        written,
        [
            json!({ "kind": "unevaluable", "count": "3", "error": "division_by_zero" }),
            json!({ "kind": "out_of_range", "count": "4", "value": "9" }),
            json!({ "kind": "unused_form", "form": 1 }),
            json!({ "kind": "shared_form", "form": 0, "categories": ["one", "other"] }),
            json!({ "kind": "split_category", "category": "other", "forms": [0, 1] }),
        ]
    );
}

#[test]
fn a_message_asks_no_more_questions_than_it_may_call_functions() {
    let calls = |count: usize| -> String {
        let each: Vec<String> = (0..count)
            .map(|number| format!("{{{number} :shop:price}}"))
            .collect();
        each.concat()
    };
    let most = Formatter::MOST_CALLS;
    let message = Message::parse(&calls(most + 1_000), "mf2").unwrap();
    let mut asked = 0_usize;
    let mut step = priced(&message);
    let written = loop {
        match step {
            Step::Done(done) => break read_json(&done.unwrap()),
            Step::Asks(task) => {
                asked = asked.saturating_add(1);
                let operand = read_json(task.question())["operand"]["value"].clone();
                let answer = json!({ "ok": { "value": operand, "text": "x" } });
                step = task.answer(&answer.to_string());
            }
        }
    };
    assert_eq!(asked, most);
    let kinds: Vec<&str> = written["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|error| error["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["too_many_calls"; 1_000]);
    assert!(!is_function_error("too_many_calls"));
}

#[test]
fn a_message_is_written_as_a_pseudo_localised_one() {
    let expanded = r#"{"preset":"expanded"}"#;
    assert_eq!(
        pseudo("Hello {name}!", "mf1", expanded).as_deref(),
        Ok("[Ĥéļļö~~ {name}!~]")
    );
    assert_eq!(
        pseudo("Hello, {$name}!", "mf2", expanded).as_deref(),
        Ok("[Ĥéļļö,~~~ {$name}!~]")
    );
    let accented = r#"{"preset":"accented"}"#;
    assert_eq!(pseudo("Hi", "mf1", accented).as_deref(), Ok("Ĥí"));
    let bracketed = r#"{"preset":"bracketed"}"#;
    assert_eq!(pseudo("Hi", "mf1", bracketed).as_deref(), Ok("[Hi]"));
    let own = json!({ "accents": false, "share": 200, "open": "(", "close": ")" });
    assert_eq!(
        pseudo("ab", "mf1", &own.to_string()).as_deref(),
        Ok("(ab~~~~)")
    );
    let other = json!({ "accents": true, "share": 0, "open": "", "close": "" });
    assert_eq!(pseudo("ab", "mf2", &other.to_string()).as_deref(), Ok("áƀ"));
}

#[test]
fn pseudo_options_are_a_preset_alone_or_all_four() {
    let neither = "the options are a preset alone, or accents, share, open and close";
    for options in [
        json!({}),
        json!({ "preset": "expanded", "share": 1 }),
        json!({ "preset": "expanded", "accents": true }),
        json!({ "preset": "expanded", "open": "" }),
        json!({ "preset": "expanded", "close": "" }),
        json!({ "share": 1, "open": "", "close": "" }),
        json!({ "accents": true, "open": "", "close": "" }),
        json!({ "accents": true, "share": 1, "close": "" }),
        json!({ "accents": true, "share": 1, "open": "" }),
    ] {
        let refused = pseudo("a", "mf1", &options.to_string()).unwrap_err();
        assert_eq!(
            (refused.kind, refused.message.as_str()),
            ("request", neither),
            "{options}"
        );
    }
    let refused = pseudo("a", "mf1", r#"{"preset":"loud"}"#).unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        ("request", "loud is no preset")
    );
    for options in [
        "no json",
        r#"{"preset":"expanded","more":1}"#,
        r#"{"preset":1}"#,
    ] {
        let refused = pseudo("a", "mf1", options).unwrap_err();
        assert_eq!(refused.kind, "request", "{options}");
        assert_ne!(refused.message, neither, "{options}");
    }
    // The syntax is read before the options, and the options before the
    // message.
    let refused = pseudo("{", "mf3", "no json").unwrap_err();
    assert_eq!(refused.message, "mf3 is no syntax; it is mf1 or mf2");
    let refused = pseudo("{", "mf1", "no json").unwrap_err();
    assert_eq!(refused.kind, "request");
}

#[test]
fn pseudo_options_past_their_bounds_are_refused_by_their_kind() {
    let asked = |share: Json, open: &str| {
        let options = json!({ "accents": true, "share": share, "open": open, "close": "" });
        pseudo("{", "mf1", &options.to_string()).map_err(|refused| {
            assert_eq!(refused.detail["errors"], json!([]));
            (refused.kind, refused.message)
        })
    };
    let share = "the text is lengthened by 200 in 100 at most".to_owned();
    for past in [
        json!(201),
        json!(65_535),
        json!(65_536),
        json!(u64::MAX),
        json!(-1),
        json!(1.5),
    ] {
        assert_eq!(asked(past, ""), Err(("share_out_of_bounds", share.clone())));
    }
    assert_eq!(
        asked(json!(0), &"x".repeat(17)),
        Err((
            "bracket_too_long",
            "a bracket is 16 bytes at most".to_owned()
        ))
    );
    assert_eq!(asked(json!(0), "{").unwrap_err().0, "bracket_character");
    let within = json!({ "accents": false, "share": 200, "open": "x".repeat(16), "close": "" });
    assert_eq!(
        pseudo("a", "mf1", &within.to_string()).as_deref(),
        Ok("xxxxxxxxxxxxxxxxa~~")
    );
}

#[test]
fn a_message_that_is_not_written_as_a_pseudo_localised_one_says_why() {
    let expanded = r#"{"preset":"expanded"}"#;
    for (text, syntax) in [("{a {b} c} {} {d", "mf1"), (".match $a * {{}}", "mf2")] {
        let unread = Message::parse(text, syntax).unwrap_err();
        let refused = pseudo(text, syntax, expanded).unwrap_err();
        assert_eq!(refused, unread);
        assert_ne!(refused.detail["errors"], json!([]));
    }
    let accented = r#"{"preset":"accented"}"#;
    let longest = "a".repeat(32_768);
    assert_eq!(
        pseudo(&longest, "mf1", accented).map(|written| written.len()),
        Ok(65_536)
    );
    let refused = pseudo(&format!("{longest}a"), "mf1", accented).unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (
            "pseudo_too_long",
            "the pseudo-localised message is longer than 65536 bytes"
        )
    );
    assert_eq!(refused.detail["errors"], json!([]));
}

#[test]
fn a_plain_message_of_laravel_is_written_by_its_segments() {
    let expanded = r#"{"preset":"expanded"}"#;
    assert_eq!(
        pseudo_laravel("{0} None|[1,*] Some :n", expanded).as_deref(),
        Ok("{0} [Ñöñé~~]|[1,*] [Šöɱé~~ :n]")
    );
    // What MF1 cannot read is a text of Laravel, and what MF1 reads as an
    // argument is one too.
    assert_eq!(pseudo_laravel("{a", expanded).as_deref(), Ok("[{á~]"));
    assert_eq!(pseudo("{a}", "mf1", expanded).as_deref(), Ok("[{a}]"));
    assert_eq!(pseudo_laravel("{a}", expanded).as_deref(), Ok("[{á}~~]"));
    let accented = r#"{"preset":"accented"}"#;
    let longest = "a".repeat(32_768);
    assert_eq!(
        pseudo_laravel(&longest, accented).map(|written| written.len()),
        Ok(65_536)
    );
    let refused = pseudo_laravel(&format!("{longest}a"), accented).unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (
            "pseudo_too_long",
            "the pseudo-localised message is longer than 65536 bytes"
        )
    );
    assert_eq!(refused.detail["errors"], json!([]));
}

#[test]
fn the_options_of_a_plain_message_are_those_of_any_other() {
    let colon = json!({ "accents": false, "share": 0, "open": ":", "close": "" });
    let refused = pseudo_laravel("a", &colon.to_string()).unwrap_err();
    assert_eq!(refused.kind, "bracket_character");
    let refused = pseudo_laravel("a", r#"{"preset":"loud"}"#).unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        ("request", "loud is no preset")
    );
    let refused = pseudo_laravel("a", "no json").unwrap_err();
    assert_eq!(refused.kind, "request");
    // Laravel is no syntax a message is parsed in.
    let refused = pseudo("a", "laravel", r#"{"preset":"accented"}"#).unwrap_err();
    assert_eq!(refused.message, "laravel is no syntax; it is mf1 or mf2");
}

#[test]
fn a_text_is_written_around_the_ranges_it_keeps() {
    let expanded = r#"{"preset":"expanded"}"#;
    let written = pseudo_keeping("Hello {{name}}!", "[[6,14]]", expanded);
    assert_eq!(written.as_deref(), Ok("[Ĥéļļö {{name}}!~~~]"));
    assert_eq!(pseudo_keeping("a", "[]", expanded).as_deref(), Ok("[á~]"));
    for keep in ["[[2,1]]", "[[0,2]]", "[[-1,1]]", "[[0,0.5]]", "[[0,1e30]]"] {
        let refused = pseudo_keeping("a", keep, expanded).unwrap_err();
        assert_eq!(
            (refused.kind, refused.message.as_str()),
            (
                "keep_out_of_place",
                "the ranges to keep are in order, within the text and between its characters"
            ),
            "{keep}"
        );
        assert_eq!(refused.detail["errors"], json!([]));
    }
    for keep in [
        "no json",
        "{}",
        "[1]",
        "[[1]]",
        "[[0,1,1]]",
        r#"[["0",1]]"#,
        "[[null,1]]",
    ] {
        let refused = pseudo_keeping("a", keep, expanded).unwrap_err();
        assert_eq!(refused.kind, "request", "{keep}");
    }
    // The options are looked at before the places of the ranges.
    let over = r#"{"accents":true,"share":201,"open":"","close":""}"#;
    let refused = pseudo_keeping("a", "[[-1,1]]", over).unwrap_err();
    assert_eq!(refused.kind, "share_out_of_bounds");
}

#[test]
fn a_message_is_written_around_the_ranges_it_keeps() {
    let expanded = r#"{"preset":"expanded"}"#;
    let written = pseudo_write_keeping("Hi &amp; {name}", "mf1", "[[3,8]]", expanded);
    assert_eq!(written.as_deref(), Ok("[Ĥí~ &amp; {name}]"));
    let written = pseudo_write_keeping("a \\{x\\} b", "mf2", "[[2,7]]", expanded);
    assert_eq!(written.as_deref(), Ok("[á \\{x\\} ƀ~]"));
    assert_eq!(
        pseudo_write_keeping("a", "mf2", "[]", expanded),
        pseudo("a", "mf2", expanded)
    );
    let written = pseudo_laravel_keeping("Hi %s, :name", "[[3,5]]", expanded);
    assert_eq!(written.as_deref(), Ok("[Ĥí %s,~~ :name]"));
    assert_eq!(
        pseudo_laravel_keeping("a", "[]", expanded),
        pseudo_laravel("a", expanded)
    );
    for keep in ["[[2,1]]", "[[0,2]]", "[[-1,1]]", "[[0,0.5]]", "[[0,1e30]]"] {
        let refused = pseudo_write_keeping("a", "mf1", keep, expanded).unwrap_err();
        assert_eq!(refused.kind, "keep_out_of_place", "{keep}");
        let refused = pseudo_laravel_keeping("a", keep, expanded).unwrap_err();
        assert_eq!(refused.kind, "keep_out_of_place", "{keep}");
    }
    // A message is read before the places of its ranges are looked at.
    let refused = pseudo_write_keeping("{", "mf1", "[[-1,1]]", expanded).unwrap_err();
    assert_eq!(refused.kind, "syntax_error");
    assert_eq!(refused.detail["errors"][0]["start"], json!(1));
    for keep in ["no json", "[1]", r#"[["0",1]]"#] {
        let refused = pseudo_write_keeping("a", "mf1", keep, expanded).unwrap_err();
        assert_eq!(refused.kind, "request", "{keep}");
        let refused = pseudo_laravel_keeping("a", keep, expanded).unwrap_err();
        assert_eq!(refused.kind, "request", "{keep}");
    }
    let refused = pseudo_write_keeping("a", "laravel", "[]", expanded).unwrap_err();
    assert_eq!(refused.kind, "request");
}
