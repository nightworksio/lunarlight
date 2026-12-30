//! `messageformat`: the question loop through a task handle, and what the
//! vectors do not ask of a message and of plural rules and forms, answered
//! as the bridge answers it.

use lunarlight_bridge::messageformat as bridge;
use lunarlight_c::messageformat::pseudo::{
    lunarlight_messageformat_pseudo, lunarlight_messageformat_pseudo_keeping,
    lunarlight_messageformat_pseudo_laravel, lunarlight_messageformat_pseudo_laravel_keeping,
    lunarlight_messageformat_pseudo_write_keeping,
};
use lunarlight_c::messageformat::{
    lunarlight_message_arguments, lunarlight_message_compare, lunarlight_message_format,
    lunarlight_messageformat_is_function_error, lunarlight_messageformat_number,
    lunarlight_plural_forms_nplurals, lunarlight_plural_forms_written,
    lunarlight_plural_rules_categories, lunarlight_plural_rules_samples,
};
use serde_json::{Value, json};

use super::surface::messageformat::{
    Message, PluralForms, PluralRules, pseudo, pseudo_keeping, pseudo_laravel,
    pseudo_laravel_keeping, pseudo_write_keeping,
};
use super::surface::{Out, Step, called};
use super::{NOT_UTF8, NOWHERE, answered, declined, said};

/// A request that names the function `shop:price`, written as a C caller
/// writes one: as text.
const PRICED: &str =
    r#"{"locale":"nl","isolate":false,"arguments":{"n":2},"functions":["shop:price"]}"#;

fn priced(message: &Message) -> Step<String> {
    message.format(PRICED)
}

fn bridged_priced(message: &bridge::Message) -> lunarlight_bridge::Step<String> {
    message.format(PRICED)
}

#[test]
fn an_application_s_function_is_asked_through_a_task_and_answered_as_the_bridge_answers() {
    let text = "{$n :shop:price currency=EUR} {$n :shop:price}";
    let message = Message::parse(text, "mf2").unwrap();
    let bridged = bridge::Message::parse(text, "mf2").unwrap();
    let (Step::Asks(task), lunarlight_bridge::Step::Asks(bridged_task)) =
        (priced(&message), bridged_priced(&bridged))
    else {
        panic!("a function of the application's is asked");
    };
    assert_eq!(task.question(), bridged_task.question());
    let answer = json!({ "ok": { "value": { "number": "2" }, "text": "€ 2,00" } }).to_string();
    let (Step::Asks(task), lunarlight_bridge::Step::Asks(bridged_task)) =
        (task.answer(&answer), bridged_task.answer(&answer))
    else {
        panic!("the second call is asked once the first is answered");
    };
    assert_eq!(task.question(), bridged_task.question());
    let last = r#"{ "error": "bad_option" }"#;
    let (Step::Done(written), lunarlight_bridge::Step::Done(bridged_written)) =
        (task.answer(last), bridged_task.answer(last))
    else {
        panic!("the message is written once every call is answered");
    };
    assert_eq!(written, bridged_written);
    let Step::Asks(unread) = priced(&message) else {
        panic!("a function of the application's is asked");
    };
    let Step::Done(refused) = unread.answer(r#"{ "ok": { "text": "x" } }"#) else {
        panic!("an answer that cannot be read ends the loop");
    };
    assert_eq!(refused.unwrap_err().kind, "request");
    let Step::Asks(unanswered) = priced(&message) else {
        panic!("a function of the application's is asked");
    };
    drop(unanswered);
}

#[test]
fn a_value_an_application_s_function_selects_by_is_asked_of_as_the_bridge_asks() {
    let text = ".local $p = {$n :shop:price} .match $p 2 {{two}} * {{other}}";
    let message = Message::parse(text, "mf2").unwrap();
    let bridged = bridge::Message::parse(text, "mf2").unwrap();
    let (Step::Asks(task), lunarlight_bridge::Step::Asks(bridged_task)) =
        (priced(&message), bridged_priced(&bridged))
    else {
        panic!("a function of the application's is asked");
    };
    let answer = json!({ "ok": { "value": { "number": "2" }, "text": "2", "selects": true } });
    let answer = answer.to_string();
    let (Step::Asks(task), lunarlight_bridge::Step::Asks(bridged_task)) =
        (task.answer(&answer), bridged_task.answer(&answer))
    else {
        panic!("the value is asked of with the keys of its variants");
    };
    assert_eq!(task.question(), bridged_task.question());
    let question: Value = serde_json::from_str(bridged_task.question()).unwrap();
    assert_eq!(question["locale"], "nl");
    let chosen = r#"{ "ok": { "matches": ["2"] } }"#;
    let (Step::Done(written), lunarlight_bridge::Step::Done(bridged_written)) =
        (task.answer(chosen), bridged_task.answer(chosen))
    else {
        panic!("the message is written once the selector answers");
    };
    assert_eq!(written, bridged_written);
}

#[test]
fn a_message_written_with_nowhere_for_its_task_or_of_no_text_is_refused() {
    let message = Message::parse("{$n :shop:price}", "mf2").unwrap();
    let request =
        json!({ "locale": "nl", "arguments": { "n": 2 }, "functions": ["shop:price"] }).to_string();
    let nowhere = called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe {
            lunarlight_message_format(
                message.0.lent(),
                request.as_ptr(),
                request.len(),
                out,
                None,
                failure,
            )
        }
    });
    assert_eq!(said(&declined(nowhere)), ("request", NOWHERE));
    let mut task = Out::uninit();
    let unread = called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe {
            lunarlight_message_format(
                message.0.lent(),
                NOT_UTF8.as_ptr(),
                2,
                out,
                Some(&mut task),
                failure,
            )
        }
    });
    assert_eq!(
        said(&declined(unread)),
        ("request", "the text is not UTF-8")
    );
}

#[test]
fn a_message_answers_as_the_bridge_s_does() {
    let text = "{$count :number} {$who}";
    let message = Message::parse(text, "mf2").unwrap();
    let bridged = bridge::Message::parse(text, "mf2").unwrap();
    assert_eq!(message.arguments(), bridged.arguments());
    assert_eq!(message.check("nl"), bridged.check("nl"));
    assert_eq!(message.check("-"), bridged.check("-"));
    let other = Message::parse("{$count :number}", "mf2").unwrap();
    let bridged_other = bridge::Message::parse("{$count :number}", "mf2").unwrap();
    assert_eq!(message.compare(&other), bridged.compare(&bridged_other));
    let unparsed = Message::parse("{", "mf2").err().unwrap();
    assert_eq!(unparsed, bridge::Message::parse("{", "mf2").err().unwrap());
    let unasked =
        called(|out, failure| lunarlight_message_compare(message.0.lent(), None, out, failure));
    assert_eq!(said(&declined(unasked)), ("request", "the source is null"));
    let none = called(|out, failure| lunarlight_message_arguments(None, out, failure));
    assert_eq!(said(&declined(none)), ("request", "the message is null"));
}

#[test]
fn a_number_and_a_function_s_error_are_read_as_the_bridge_reads_them() {
    for number in ["1e3", "1.0", "01"] {
        let read = answered(|out, failure| {
            // SAFETY: the number is lent for the call.
            unsafe { lunarlight_messageformat_number(number.as_ptr(), number.len(), out, failure) }
        });
        assert_eq!(read, bridge::number(number));
    }
    for kind in ["bad_operand", "syntax_error", "wrong"] {
        let is = called(|out, failure| {
            // SAFETY: the kind is lent for the call.
            unsafe {
                lunarlight_messageformat_is_function_error(kind.as_ptr(), kind.len(), out, failure)
            }
        });
        assert_eq!(is, Ok(bridge::is_function_error(kind)));
    }
}

#[test]
fn a_message_is_written_as_a_pseudo_localised_one_as_the_bridge_writes_it() {
    let expanded = r#"{"preset":"expanded"}"#;
    let own = r#"{"accents":false,"share":201,"open":"","close":""}"#;
    for (text, syntax, options) in [
        ("Hello {name}!", "mf1", expanded),
        ("Hello, {$name}!", "mf2", expanded),
        ("{", "mf1", expanded),
        ("a", "mf3", expanded),
        ("a", "mf1", own),
        ("a", "mf1", "no json"),
    ] {
        assert_eq!(
            pseudo(text, syntax, options),
            bridge::pseudo(text, syntax, options),
            "{text}"
        );
    }
    assert_eq!(pseudo("Hi", "mf1", expanded).as_deref(), Ok("[Ĥí~]"));
    // Each of the three texts is read as UTF-8.
    let lent = [b"a".as_slice(), b"mf1", expanded.as_bytes()];
    for place in 0..lent.len() {
        let mut given = lent;
        given[place] = NOT_UTF8;
        let [text, syntax, options] = given;
        let unread = answered(|out, failure| {
            // SAFETY: all three are lent for the call.
            unsafe {
                lunarlight_messageformat_pseudo(
                    text.as_ptr(),
                    text.len(),
                    syntax.as_ptr(),
                    syntax.len(),
                    options.as_ptr(),
                    options.len(),
                    out,
                    failure,
                )
            }
        });
        assert_eq!(
            said(&declined(unread)),
            ("request", "the text is not UTF-8"),
            "{place}"
        );
    }
}

#[test]
fn a_plain_message_of_laravel_is_written_as_the_bridge_writes_it() {
    let expanded = r#"{"preset":"expanded"}"#;
    let own = r#"{"accents":false,"share":0,"open":":","close":""}"#;
    for (text, options) in [
        ("{0} None|[1,*] Some :n", expanded),
        ("{", expanded),
        ("a", own),
        ("a", "no json"),
    ] {
        assert_eq!(
            pseudo_laravel(text, options),
            bridge::pseudo_laravel(text, options),
            "{text}"
        );
    }
    assert_eq!(pseudo_laravel("Hi :n", expanded).as_deref(), Ok("[Ĥí~ :n]"));
    // Both texts are read as UTF-8.
    let lent = [b"a".as_slice(), expanded.as_bytes()];
    for place in 0..lent.len() {
        let mut given = lent;
        given[place] = NOT_UTF8;
        let [text, options] = given;
        let unread = answered(|out, failure| {
            // SAFETY: both are lent for the call.
            unsafe {
                lunarlight_messageformat_pseudo_laravel(
                    text.as_ptr(),
                    text.len(),
                    options.as_ptr(),
                    options.len(),
                    out,
                    failure,
                )
            }
        });
        assert_eq!(
            said(&declined(unread)),
            ("request", "the text is not UTF-8"),
            "{place}"
        );
    }
}

#[test]
fn plural_rules_and_forms_answer_as_the_bridge_s_do() {
    let rules = PluralRules::cardinal("en").unwrap();
    let bridged = bridge::PluralRules::cardinal("en").unwrap();
    let categories =
        called(|out, failure| lunarlight_plural_rules_categories(rules.0.lent(), out, failure));
    assert_eq!(
        super::surface::text(categories.unwrap()),
        bridged.categories()
    );
    let samples =
        called(|out, failure| lunarlight_plural_rules_samples(rules.0.lent(), out, failure));
    assert_eq!(super::surface::text(samples.unwrap()), bridged.samples());
    assert_eq!(rules.category("1"), bridged.category("1"));
    assert_eq!(rules.category("x"), bridged.category("x"));
    let ordinal = PluralRules::ordinal("en").unwrap();
    assert_eq!(
        ordinal.category("2"),
        bridge::PluralRules::ordinal("en").unwrap().category("2")
    );
    assert_eq!(
        declined(PluralRules::cardinal("-")),
        declined(bridge::PluralRules::cardinal("-"))
    );
    let value = "nplurals=2; plural=n != 1;";
    let forms = PluralForms::parse(value).unwrap();
    let bridged = bridge::PluralForms::parse(value).unwrap();
    let nplurals =
        called(|out, failure| lunarlight_plural_forms_nplurals(forms.0.lent(), out, failure));
    assert_eq!(nplurals, Ok(bridged.nplurals()));
    let written =
        called(|out, failure| lunarlight_plural_forms_written(forms.0.lent(), out, failure));
    assert_eq!(super::surface::text(written.unwrap()), bridged.written());
    for count in ["1", "2", "x"] {
        assert_eq!(forms.evaluate(count), bridged.evaluate(count));
        assert_eq!(forms.form(count), bridged.form(count));
    }
    assert_eq!(forms.categories("en"), bridged.categories("en"));
    let header = "Language: nl\nPlural-Forms: nplurals=2; plural=n != 1;\n";
    let found = PluralForms::from_header(header).unwrap().unwrap();
    assert_eq!(found.written(), bridged.written());
    assert!(
        PluralForms::from_header("Language: nl\n")
            .unwrap()
            .is_none()
    );
    let twice = format!("{header}Plural-Forms: nplurals=1; plural=0;\n");
    assert_eq!(
        declined(PluralForms::from_header(&twice)),
        declined(bridge::PluralForms::from_header(&twice))
    );
    let unread: Value =
        serde_json::to_value(declined(PluralForms::parse("nplurals=")).detail).unwrap();
    assert!(unread["errors"].is_array());
    let none = called(|out, failure| lunarlight_plural_forms_nplurals(None, out, failure));
    assert_eq!(
        said(&declined(none)),
        ("request", "the forms handle is null")
    );
}

#[test]
fn a_text_is_written_around_what_it_keeps_as_the_bridge_writes_it() {
    let expanded = r#"{"preset":"expanded"}"#;
    for (text, keep, options) in [
        ("Hello {{name}}!", "[[6,14]]", expanded),
        ("a", "[[2,1]]", expanded),
        ("a", "no json", expanded),
        ("a", "[]", "no json"),
    ] {
        assert_eq!(
            pseudo_keeping(text, keep, options),
            bridge::pseudo_keeping(text, keep, options),
            "{text}"
        );
    }
    let written = pseudo_keeping("Hi %s", "[[3,5]]", expanded);
    assert_eq!(written.as_deref(), Ok("[Ĥí~ %s]"));
    // Each of the three texts is read as UTF-8.
    let lent = [b"a".as_slice(), b"[]", expanded.as_bytes()];
    for place in 0..lent.len() {
        let mut given = lent;
        given[place] = NOT_UTF8;
        let [text, keep, options] = given;
        let unread = answered(|out, failure| {
            // SAFETY: all three are lent for the call.
            unsafe {
                lunarlight_messageformat_pseudo_keeping(
                    text.as_ptr(),
                    text.len(),
                    keep.as_ptr(),
                    keep.len(),
                    options.as_ptr(),
                    options.len(),
                    out,
                    failure,
                )
            }
        });
        assert_eq!(
            said(&declined(unread)),
            ("request", "the text is not UTF-8"),
            "{place}"
        );
    }
}

#[test]
fn a_message_is_written_around_what_it_keeps_as_the_bridge_writes_it() {
    let expanded = r#"{"preset":"expanded"}"#;
    for (text, syntax, keep, options) in [
        ("Hi &amp; {name}", "mf1", "[[3,8]]", expanded),
        ("{", "mf1", "[[2,1]]", expanded),
        ("a", "mf2", "[[2,1]]", expanded),
        ("a", "mf2", "no json", expanded),
        ("a", "laravel", "[]", expanded),
        ("a", "mf2", "[]", "no json"),
    ] {
        assert_eq!(
            pseudo_write_keeping(text, syntax, keep, options),
            bridge::pseudo_write_keeping(text, syntax, keep, options),
            "{text}"
        );
    }
    for (text, keep, options) in [
        ("Hi %s, :name", "[[3,5]]", expanded),
        ("a", "[[2,1]]", expanded),
        ("a", "no json", expanded),
        ("a", "[]", "no json"),
    ] {
        assert_eq!(
            pseudo_laravel_keeping(text, keep, options),
            bridge::pseudo_laravel_keeping(text, keep, options),
            "{text}"
        );
    }
    let written = pseudo_write_keeping("Hi &amp; {$n}", "mf2", "[[3,8]]", expanded);
    assert_eq!(written.as_deref(), Ok("[Ĥí~ &amp; {$n}]"));
    let written = pseudo_laravel_keeping("Hi %s", "[[3,5]]", expanded);
    assert_eq!(written.as_deref(), Ok("[Ĥí~ %s]"));
    // Each of the texts is read as UTF-8.
    let lent = [b"a".as_slice(), b"mf2", b"[]", expanded.as_bytes()];
    for place in 0..lent.len() {
        let mut given = lent;
        given[place] = NOT_UTF8;
        let [text, syntax, keep, options] = given;
        let unread = answered(|out, failure| {
            // SAFETY: all four are lent for the call.
            unsafe {
                lunarlight_messageformat_pseudo_write_keeping(
                    text.as_ptr(),
                    text.len(),
                    syntax.as_ptr(),
                    syntax.len(),
                    keep.as_ptr(),
                    keep.len(),
                    options.as_ptr(),
                    options.len(),
                    out,
                    failure,
                )
            }
        });
        assert_eq!(
            said(&declined(unread)),
            ("request", "the text is not UTF-8"),
            "{place}"
        );
        if place == 1 {
            continue;
        }
        let [text, _, keep, options] = given;
        let unread = answered(|out, failure| {
            // SAFETY: all three are lent for the call.
            unsafe {
                lunarlight_messageformat_pseudo_laravel_keeping(
                    text.as_ptr(),
                    text.len(),
                    keep.as_ptr(),
                    keep.len(),
                    options.as_ptr(),
                    options.len(),
                    out,
                    failure,
                )
            }
        });
        assert_eq!(
            said(&declined(unread)),
            ("request", "the text is not UTF-8"),
            "{place}"
        );
    }
}
