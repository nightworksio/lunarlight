use crate::{
    Arguments, Call, Formatter, FunctionErrorKind, Input, Message, MessageError, MessageFunction,
    Options, Resolved, Syntax, Value,
};

fn written(text: &str, arguments: &Arguments) -> (String, Vec<&'static str>) {
    let message = Message::parse(text, Syntax::Two).unwrap();
    let formatter = Formatter::new("en".parse().unwrap()).isolating(false);
    let written = formatter.format(&message, arguments);
    let errors = written.errors.iter().map(MessageError::kind);
    (written.to_string(), errors.collect())
}

#[test]
fn a_long_value_is_not_written_for_ever() {
    let half = "a".repeat(Formatter::MOST_BYTES / 2);
    let arguments = Arguments::new().with("a", half.as_str()).with("b", "b");
    let (text, errors) = written("{$a}{$a}{$b}{$b}", &arguments);
    assert_eq!(text, format!("{half}{half}b{{$b}}"));
    assert_eq!(errors, ["too_long"]);

    let (text, errors) = written("{$a}{$b}{$a}{$b}{#c d=$b /}", &arguments);
    assert_eq!(text, format!("{half}b{half}{{$b}}"));
    assert_eq!(errors, ["too_long", "too_long", "bad_option"]);
}

#[test]
fn a_value_is_one_that_is_given_or_declared() {
    let arguments = Arguments::new().with("n", 2);
    let text = ".local $m = {$n :integer} {{{$n} {$m} {$o} {$n :shop:price}}}";
    let (text, errors) = written(text, &arguments);
    assert_eq!(text, "2 2 {$o} {$n}");
    assert_eq!(errors, ["unresolved_variable", "unknown_function"]);
}

#[test]
fn a_value_is_found_by_any_form_of_its_name() {
    let arguments = Arguments::new()
        .with("a\u{30A}", "first")
        .with("\u{E5}", String::from("last"));
    assert_eq!(written("{$\u{E5}}", &arguments), ("last".into(), vec![]));
    assert_eq!(Value::from(String::from("a")), Value::from("a"));
}

/// A function that writes its value's text as it is, and says it selects
/// though it has no way to.
struct Echo;

impl MessageFunction for Echo {
    fn format(&self, call: &Call) -> Result<Resolved, FunctionErrorKind> {
        let text = call.operand.and_then(Input::text);
        let text = text.ok_or(FunctionErrorKind::BadOperand)?;
        Ok(Resolved {
            selects: true,
            ..Resolved::from(text)
        })
    }
}

#[test]
fn a_function_is_found_by_any_form_of_its_name() {
    let message = Message::parse("{a :x:\u{E5}}", Syntax::Two).unwrap();
    let formatter = Formatter::new("en".parse().unwrap()).isolating(false);
    let written = formatter
        .with("x:a\u{30A}", &Echo)
        .format(&message, &Arguments::new());
    assert_eq!(written.to_string(), "a");
    assert_eq!(written.errors, []);
}

#[test]
fn a_function_that_says_it_selects_and_cannot_is_a_bad_selector() {
    let text = ".local $x = {a :x:echo} .match $x a {{a}} * {{other}}";
    let message = Message::parse(text, Syntax::Two).unwrap();
    let formatter = Formatter::new("en".parse().unwrap()).with("x:echo", &Echo);
    let written = formatter.format(&message, &Arguments::new());
    assert_eq!(written.to_string(), "other");
    let errors: Vec<_> = written.errors.iter().map(MessageError::kind).collect();
    assert_eq!(errors, ["bad_selector"]);
}

#[test]
fn what_the_message_says_of_a_value_itself_is_text() {
    let arguments = Arguments::new().with("l", vec!["a".to_owned()]);
    let (text, errors) = written("{a :string u:id=$l u:dir=$l}", &arguments);
    assert_eq!(text, "a");
    assert_eq!(errors, ["bad_option", "bad_option"]);
}

#[test]
fn a_value_is_given_to_a_function_with_its_options() {
    let input = Input::from(Value::from(2));
    assert_eq!(input.text().as_deref(), Some("2"));
    assert_eq!(input.options, Options::new());
    assert_eq!(Input::new(vec!["a".to_owned()].into()).text(), None);
    let resolved = Resolved::from("a".to_owned());
    assert_eq!(resolved.value, Value::from("a"));
    assert_eq!(resolved.text, Ok("a".to_owned()));
    assert!(!resolved.selects);
}
