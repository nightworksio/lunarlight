use crate::{Arguments, Formatter, Message, MessageError, Syntax, Value};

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
