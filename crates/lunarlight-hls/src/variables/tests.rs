use super::*;

fn variables(pairs: &[(&str, &str)]) -> Variables {
    pairs
        .iter()
        .try_fold(Variables::new(), |variables, (name, value)| {
            variables.with(name, value)
        })
        .unwrap()
}

#[test]
fn a_variable_is_named_in_letters_digits_dash_and_underscore() {
    assert!(is_name("a-B_9"));
    for refused in ["", "a b", "a.b", "é", "{$a}"] {
        assert!(!is_name(refused), "{refused}");
    }
}

#[test]
fn a_variable_is_defined_once_with_a_value_a_quoted_string_can_hold() {
    let defined = variables(&[("b", "2"), ("a", "")]);
    assert_eq!(defined.get("a"), Some(""));
    assert_eq!(defined.get("b"), Some("2"));
    assert_eq!(defined.get("B"), None);
    assert_eq!(defined.iter().collect::<Vec<_>>(), [("b", "2"), ("a", "")]);
    assert_eq!(defined.len(), 2);
    assert!(!defined.is_empty());
    assert!(Variables::new().is_empty());
    assert_eq!(defined.clone().with("a", "x"), None);
    assert_eq!(defined.clone().with("c d", "x"), None);
    assert_eq!(defined.clone().with("c", "\""), None);
    assert_eq!(defined.clone().with("c", "\n"), None);
    assert_eq!(defined.with("c", "\r"), None);
}

#[test]
fn variables_never_show_their_values() {
    let shown = format!("{:?}", variables(&[("token", "hush")]));
    assert_eq!(shown, "Variables { len: 1, .. }");
}

#[test]
fn a_reference_is_a_name_between_braces_and_anything_else_is_text() {
    assert_eq!(first_reference("a{$b}c"), Some((1, "b")));
    assert_eq!(first_reference("{$}{$a b}{$-_9}"), Some((9, "-_9")));
    assert_eq!(first_reference("{${$a}"), Some((2, "a")));
    assert_eq!(first_reference("{$a"), None);
    assert_eq!(first_reference("$a}"), None);
    assert_eq!(first_reference(""), None);
}

#[test]
fn each_reference_is_replaced_once_and_its_value_never_read_again() {
    let defined = variables(&[("a", "{$b}"), ("b", "2")]);
    let mut budget = 100;
    assert_eq!(
        substituted("x{$a}y{$b}{$c", &defined, &mut budget),
        Ok(Cow::Owned::<str>("x{$b}y2{$c".to_owned()))
    );
    assert_eq!(budget, 95);
    assert_eq!(
        substituted("plain", &defined, &mut budget),
        Ok(Cow::Borrowed("plain"))
    );
}

#[test]
fn a_reference_to_a_variable_not_defined_is_refused_where_it_stands() {
    let defined = variables(&[("a", "1")]);
    let mut budget = 100;
    assert_eq!(
        substituted("{$a}/{$z}", &defined, &mut budget),
        Err(Unreplaced::Undefined(5))
    );
}

#[test]
fn what_references_add_is_held_to_the_budget() {
    let defined = variables(&[("a", "123")]);
    let mut budget = 6;
    assert!(substituted("{$a}{$a}", &defined, &mut budget).is_ok());
    assert_eq!(budget, 0);
    assert_eq!(
        substituted("{$a}", &defined, &mut budget),
        Err(Unreplaced::Expanded)
    );
    let mut empty = 0;
    let none = variables(&[("e", "")]);
    assert!(substituted("{$e}", &none, &mut empty).is_ok());
}

#[test]
fn a_query_parameter_is_the_first_of_its_name_with_a_value_decoded() {
    let address = "https://a.example/p.m3u8?x&%61=1%2F2&a=3&b=+#a=4";
    assert_eq!(query_parameter(address, "a"), Ok("1/2".to_owned()));
    assert_eq!(query_parameter(address, "b"), Ok("+".to_owned()));
    assert_eq!(query_parameter(address, "x"), Err(Unqueried::Missing));
    assert_eq!(query_parameter(address, "c"), Err(Unqueried::Missing));
    assert_eq!(
        query_parameter("https://a.example/p.m3u8", "a"),
        Err(Unqueried::Missing)
    );
    assert_eq!(query_parameter("https://a/?a=", "a"), Ok(String::new()));
}

#[test]
fn a_query_parameter_a_quoted_string_cannot_hold_is_refused() {
    for bad in ["%22", "%0A", "%0d", "%FF", "%", "%4", "%4G", "%+1"] {
        assert_eq!(
            query_parameter(&format!("https://a/?a={bad}"), "a"),
            Err(Unqueried::Bad),
            "{bad}"
        );
    }
    assert_eq!(
        query_parameter("https://a/?%ZZ=1&a=2", "a"),
        Ok("2".to_owned())
    );
}
