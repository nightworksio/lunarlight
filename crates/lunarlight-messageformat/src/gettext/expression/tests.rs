use super::*;

fn read(text: &str) -> Result<Node, Fault> {
    Parser::read(text, 0)
}

fn written(text: &str) -> String {
    read(text).unwrap().to_string()
}

fn value_of(text: &str, n: u64) -> Result<u64, EvaluationError> {
    read(text).unwrap().value(n, 100)
}

fn error(text: &str) -> (&'static str, Span) {
    let error = read(text).unwrap_err();
    (error.reason.name(), error.span)
}

#[test]
fn an_expression_is_read_as_c_reads_it() {
    assert_eq!(value_of("n != 1", 1), Ok(0));
    assert_eq!(value_of("(n != 1)", 2), Ok(1));
    assert_eq!(value_of("n==1 ? 0 : n==2 ? 1 : 2", 2), Ok(1));
    assert_eq!(value_of("n==1 ? 0 : n==2 ? 1 : 2", 7), Ok(2));
    assert_eq!(value_of("1 + 2 * 3 - 4 / 2 % 3", 0), Ok(5));
    assert_eq!(value_of("n > 1 && n < 5 || !n", 0), Ok(1));
    assert_eq!(value_of("n > 1 && n < 5 || !n", 5), Ok(0));
    assert_eq!(value_of("n >= 2 && n <= 4", 4), Ok(1));
    assert_eq!(value_of("n >= 2 && n <= 4", 1), Ok(0));
    assert_eq!(value_of("n == 3", 3), Ok(1));
    assert_eq!(value_of("0", 3), Ok(0));
    assert_eq!(value_of("010", 3), Ok(10));
    assert_eq!(value_of("\tn\t%\t10 ", 13), Ok(3));
}

#[test]
fn each_operator_binds_as_tightly_as_in_c() {
    for (text, grouped) in [
        ("n - 1 - 1", "n - 1 - 1"),
        ("n - (1 - 1)", "n - (1 - 1)"),
        ("(n - 1) - 1", "n - 1 - 1"),
        ("n / 2 * 3 % 4", "n / 2 * 3 % 4"),
        ("n + 2 * 3", "n + 2 * 3"),
        ("(n + 2) * 3", "(n + 2) * 3"),
        ("n < 2 == 1 > n", "n < 2 == 1 > n"),
        ("n < (2 == 1)", "n < (2 == 1)"),
        ("n || n && n", "n || n && n"),
        ("(n || n) && n", "(n || n) && n"),
        ("n == 1 != 0", "n == 1 != 0"),
        ("n == (1 != 0)", "n == (1 != 0)"),
        ("!n == 0", "!n == 0"),
        ("!(n == 0)", "!(n == 0)"),
        ("!!n", "!!n"),
        ("n ? 1 : n ? 2 : 3", "n ? 1 : n ? 2 : 3"),
        ("(n ? 1 : n) ? 2 : 3", "(n ? 1 : n) ? 2 : 3"),
        ("n ? n ? 1 : 2 : 3", "n ? n ? 1 : 2 : 3"),
        ("n || n ? 1 : 2", "n || n ? 1 : 2"),
        ("n + (n ? 1 : 2)", "n + (n ? 1 : 2)"),
        ("!(n ? 1 : 2)", "!(n ? 1 : 2)"),
        ("((((n))))", "n"),
    ] {
        assert_eq!(written(text), grouped, "{text}");
        assert_eq!(written(grouped), grouped, "{grouped}");
    }
}

#[test]
fn every_operator_is_reckoned_as_c_reckons_with_unsigned_long() {
    let max = u64::MAX;
    for (text, n, value) in [
        ("n || 0", 2, 1),
        ("0 || n", 2, 1),
        ("0 || n", 0, 0),
        ("n && 2", 3, 1),
        ("n && 0", 3, 0),
        ("n < 2", 1, 1),
        ("n < 2", 2, 0),
        ("n > 2", 3, 1),
        ("n > 2", 2, 0),
        ("n <= 2", 2, 1),
        ("n <= 2", 3, 0),
        ("n >= 2", 2, 1),
        ("n >= 2", 1, 0),
        ("n == 2", 2, 1),
        ("n != 2", 2, 0),
        ("n + 2", 3, 5),
        ("n - 2", 3, 1),
        ("n * 2", 3, 6),
        ("n / 2", 7, 3),
        ("n % 4", 7, 3),
        ("!n", 0, 1),
        ("!n", 9, 0),
        ("n - 1", 0, max),
        ("n + 1", max, 0),
        ("n * 2", max, max - 1),
        ("n - 1 > 5", 0, 1),
        ("18446744073709551615", 0, max),
    ] {
        assert_eq!(value_of(text, n), Ok(value), "{text} for {n}");
    }
}

#[test]
fn a_division_by_zero_is_answered_only_where_it_is_reached() {
    for (text, n) in [
        ("n / 0", 1),
        ("n % 0", 1),
        ("1 / (n - 1)", 1),
        ("n / 0 ? 1 : 0", 1),
        ("n ? n / 0 : 0", 1),
        ("n ? 0 : n / 0", 0),
        ("!(n / 0)", 1),
        ("n / 0 + 1", 1),
        ("1 + n / 0", 1),
        ("n / 0 || 1", 1),
        ("1 && n % 0", 1),
    ] {
        assert_eq!(
            value_of(text, n),
            Err(EvaluationError::DivisionByZero),
            "{text}"
        );
    }
    assert_eq!(value_of("n == 0 || 1 / n", 0), Ok(1));
    assert_eq!(value_of("n && 1 / n", 0), Ok(0));
    assert_eq!(value_of("n ? 1 / n : 7", 0), Ok(7));
    assert_eq!(value_of("n ? 7 : 1 / n", 1), Ok(7));
}

#[test]
fn a_node_too_deep_fails_only_where_it_is_reached() {
    let chain = |links: usize| format!("n{}", " + 1".repeat(links));
    let deepest = read(&chain(99)).unwrap();
    assert_eq!(deepest.value(0, 100), Ok(99));
    assert_eq!(deepest.value(0, 99), Err(EvaluationError::TooDeep));
    assert_eq!(
        read(&chain(100)).unwrap().value(0, 100),
        Err(EvaluationError::TooDeep)
    );
    let lazy = format!("n ? 1 : {}", chain(99));
    assert_eq!(read(&lazy).unwrap().value(1, 100), Ok(1));
    assert_eq!(
        read(&lazy).unwrap().value(0, 100),
        Err(EvaluationError::TooDeep)
    );
    assert_eq!(
        read("n").unwrap().value(0, 0),
        Err(EvaluationError::TooDeep)
    );
    assert_eq!(
        read("!n").unwrap().value(0, 1),
        Err(EvaluationError::TooDeep)
    );
    assert_eq!(read("!n").unwrap().value(0, 2), Ok(1));
}

#[test]
fn what_is_no_expression_is_refused_where_it_goes_wrong() {
    for (text, kind, span) in [
        ("", "syntax_error", 0..0),
        ("n ?", "syntax_error", 3..3),
        ("n ? 1", "syntax_error", 5..5),
        ("n ? 1 2", "syntax_error", 6..7),
        ("(n", "syntax_error", 2..2),
        ("(n 1)", "syntax_error", 3..4),
        ("x", "syntax_error", 0..1),
        ("é", "syntax_error", 0..2),
        ("n é", "syntax_error", 2..4),
        ("n )", "syntax_error", 2..3),
        ("n +", "syntax_error", 3..3),
        ("n = 1", "syntax_error", 2..3),
        ("n & 1", "syntax_error", 2..3),
        ("n | 1", "syntax_error", 2..3),
        ("!= n", "syntax_error", 0..1),
        ("-n", "syntax_error", 0..1),
        ("nn", "syntax_error", 1..2),
        ("2n", "syntax_error", 1..2),
        ("n\n", "syntax_error", 1..2),
        ("18446744073709551616", "too_large", 0..20),
        ("n + 99999999999999999999", "too_large", 4..24),
    ] {
        assert_eq!(error(text), (kind, span), "{text:?}");
    }
    let place = Parser::read("n +", 10).unwrap_err().span;
    assert_eq!(place, 13..13);
}

#[test]
fn an_expression_has_a_bounded_number_of_nodes() {
    let most = format!("n{}", " + n".repeat(127));
    assert!(read(&most).is_ok());
    let more = format!("{most} + n");
    assert_eq!(error(&more), ("too_many", 512..513));
    let more = format!("{most} ? 1 : 2");
    assert_eq!(error(&more), ("too_many", 512..513));
    let more = format!("{most} + !n");
    assert_eq!(error(&more), ("too_many", 512..513));
    let more = format!("{most} + 12");
    assert_eq!(error(&more), ("too_many", 512..514));
    let most = format!("!{most}");
    assert!(read(&most).is_ok());
    assert_eq!(error(&format!("{most} + n")), ("too_many", 511..512));
}

#[test]
fn an_expression_has_a_bounded_depth() {
    let open = |text: &str, times: usize| text.repeat(times);
    let deepest = format!("{}n{}", open("(", 32), open(")", 32));
    assert_eq!(written(&deepest), "n");
    let deeper = format!("{}n{}", open("(", 33), open(")", 33));
    assert_eq!(error(&deeper), ("too_deep", 32..33));
    assert_eq!(
        written(&format!("{}n", open("!", 32))),
        format!("{}n", open("!", 32))
    );
    assert_eq!(error(&format!("{}n", open("!", 33))), ("too_deep", 32..33));
    let choices = format!("{}0", open("n ? 0 : ", 32));
    assert!(read(&choices).is_ok());
    let choices = format!("{}0", open("n ? 0 : ", 33));
    assert_eq!(error(&choices), ("too_deep", 258..259));
    let mixed = format!("{}n", open("(!n ? ", 17));
    assert_eq!(error(&mixed), ("too_deep", 96..97));
    let closed = format!("{}{}", open("(n) + ", 40), "n");
    assert!(read(&closed).is_ok());
    let then = format!("{}{}", open("(n ? 1 : 2) + ", 40), "n");
    assert!(read(&then).is_ok());
    let nots = format!("{}{}", open("!n + ", 40), "n");
    assert!(read(&nots).is_ok());
}

/// How many nodes `text` has, and what it is written as.
fn counted(text: &str) -> (usize, String) {
    let mut parser = Parser {
        text,
        at: 0,
        base: 0,
        nodes: 0,
        open: 0,
    };
    let node = parser.choice().unwrap();
    (parser.nodes, node.to_string())
}

#[test]
fn no_node_is_written_in_more_bytes_than_the_largest_number() {
    let largest = u64::MAX.to_string();
    assert_eq!(largest.len(), Node::MOST_WIDTH);
    for (text, nodes, grouped) in [
        (largest.as_str(), 1, largest.as_str()),
        ("n", 1, "n"),
        ("!n", 2, "!n"),
        ("n>=n", 3, "n >= n"),
        ("n*(n>=n)", 5, "n * (n >= n)"),
        ("(n||n)&&n", 5, "(n || n) && n"),
        ("n?n:n", 4, "n ? n : n"),
        ("(n?n:n)?n:n", 7, "(n ? n : n) ? n : n"),
        ("!(n?n:n)", 5, "!(n ? n : n)"),
        ("!!(n-(n-n))", 7, "!!(n - (n - n))"),
    ] {
        assert_eq!(counted(text), (nodes, grouped.to_owned()), "{text}");
        assert!(grouped.len() <= Node::MOST_WIDTH * nodes, "{text}");
    }
    let operands = written("18446744073709551615*(18446744073709551615>=18446744073709551615)");
    assert_eq!(operands.len(), 3 * Node::MOST_WIDTH + 3 + 6);
    let branches = format!("({largest}?{largest}:{largest})?{largest}:{largest}");
    assert_eq!(written(&branches).len(), 5 * Node::MOST_WIDTH + 6 + 8);
}
