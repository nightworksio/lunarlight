use super::*;
use crate::ast::{Extended, Length, Moment, Pin, Select};

/// `query`, every operator in parentheses of its own.
fn shape(query: &str) -> String {
    match parse(query, Limits::new()) {
        Ok(tree) => written(&tree.root),
        Err(fault) => format!("{fault:?}"),
    }
}

fn written(expr: &Expr) -> String {
    match &expr.node {
        Node::Number(number) => number.to_string(),
        Node::Text(text) => format!("{text:?}"),
        Node::Select(select) => selected(select),
        Node::Range(select, length) => format!("{}[{}]", selected(select), long(length)),
        Node::Subquery(subquery) => format!(
            "{}[{}:{}]{}",
            written(&subquery.of),
            long(&subquery.range),
            subquery.step.as_ref().map(long).unwrap_or_default(),
            moved(&subquery.moment)
        ),
        Node::Paren(within) => format!("<{}>", written(within)),
        Node::Signed(negative, within) => {
            format!("{}{}", if *negative { "-" } else { "+" }, written(within))
        }
        Node::Binary(binary) => format!(
            "({} {:?} {})",
            written(&binary.left),
            binary.operator,
            written(&binary.right)
        ),
        Node::Aggregate(aggregate) => format!(
            "{:?}{}{:?}({}{})",
            aggregate.by,
            if aggregate.without {
                " without "
            } else {
                " by "
            },
            aggregate.labels,
            aggregate
                .parameter
                .as_ref()
                .map(|parameter| written(parameter) + ",")
                .unwrap_or_default(),
            written(&aggregate.of)
        ),
        Node::Call(call) => {
            let arguments: Vec<String> = call.arguments.iter().map(written).collect();
            format!("{}({})", call.function.name, arguments.join(","))
        }
    }
}

fn selected(select: &Select) -> String {
    let matchers: Vec<String> = select
        .matchers
        .iter()
        .map(|it| format!("{}{:?}{}", it.name(), it.comparison(), it.value()))
        .collect();
    let extended = match select.extended {
        None => "",
        Some(Extended::Anchored) => "|",
        Some(Extended::Smoothed) => "~",
    };
    format!(
        "{}{}{extended}",
        matchers.join(",").replace("__name__Equal", ""),
        moved(&select.moment)
    )
}

fn moved(moment: &Moment) -> String {
    let pin = match moment.pinned {
        None => String::new(),
        Some(Pin::At(at)) => format!("@{at}"),
        Some(Pin::Start) => "@start".to_owned(),
        Some(Pin::End) => "@end".to_owned(),
    };
    let offset = moment
        .offset
        .as_ref()
        .map(|length| format!(" -{}", long(length)));
    pin + &offset.unwrap_or_default()
}

fn long(length: &Length) -> String {
    match length {
        Length::Seconds(seconds) => seconds.to_string(),
        Length::Step => "step".to_owned(),
        Length::Range => "range".to_owned(),
        Length::Negative(length) => format!("-{}", long(length)),
        Length::Paren(length) => format!("<{}>", long(length)),
        Length::Pick(largest, one, other) => {
            format!(
                "{}({},{})",
                if *largest { "max" } else { "min" },
                long(one),
                long(other)
            )
        }
        Length::Both(by, one, other) => format!("({} {by:?} {})", long(one), long(other)),
    }
}

#[test]
fn an_operator_holds_its_operands_as_strongly_as_prometheus_says() {
    for (query, wanted) in [
        (
            "1 + 2 * 3",
            "(1 Arithmetic(Add) (2 Arithmetic(Multiply) 3))",
        ),
        (
            "1 - 2 - 3",
            "((1 Arithmetic(Subtract) 2) Arithmetic(Subtract) 3)",
        ),
        ("2 ^ 3 ^ 4", "(2 Arithmetic(Power) (3 Arithmetic(Power) 4))"),
        ("-a ^ 2", "-(a Arithmetic(Power) 2)"),
        ("-1 ^ 2", "-(1 Arithmetic(Power) 2)"),
        ("-1 * 2", "(-1 Arithmetic(Multiply) 2)"),
        ("2 ^ -1", "(2 Arithmetic(Power) -1)"),
        ("- + -1", "1"),
        ("-(1)", "-<1>"),
        ("a or b and c", "(a Set(Or) (b Set(And) c))"),
        ("a and b unless c", "((a Set(And) b) Set(Unless) c)"),
        ("a and b > 1", "(a Set(And) (b Compare(More) 1))"),
        ("a == b + 1", "(a Compare(Equal) (b Arithmetic(Add) 1))"),
        (
            "a atan2 b bitand c / d",
            "(((a Arithmetic(Atan2) b) Arithmetic(And) c) Arithmetic(Divide) d)",
        ),
    ] {
        assert_eq!(shape(query), wanted, "{query}");
    }
}

#[test]
fn each_sign_is_its_operator() {
    for (sign, wanted) in [
        ("!=", "Compare(NotEqual)"),
        ("<", "Compare(Less)"),
        ("<=", "Compare(AtMost)"),
        (">=", "Compare(AtLeast)"),
        ("%", "Arithmetic(Remainder)"),
        ("bitor", "Arithmetic(Or)"),
        ("bitxor", "Arithmetic(Xor)"),
        ("</", "Trim(\"</\")"),
        (">/", "Trim(\">/\")"),
    ] {
        assert_eq!(shape(&format!("a {sign} b")), format!("(a {wanted} b)"));
    }
}

#[test]
fn a_length_is_worked_out_in_the_order_it_is_written_in() {
    for (query, wanted) in [
        ("a[1m + 2 * 3]", "a[(60 Add (2 Multiply 3))]"),
        ("a[9 - 2 - 3]", "a[((9 Subtract 2) Subtract 3)]"),
        ("a[2 ^ 3 ^ 2]", "a[(2 Power (3 Power 2))]"),
        ("a[-(1m) + step()]", "a[(-<60> Add step)]"),
        ("a[max_of(range(), 5)]", "a[max(range,5)]"),
        ("a[min_of(1, 5) % 7]", "a[(min(1,5) Remainder 7)]"),
        ("a offset 1m * 2", "(a -60 Arithmetic(Multiply) 2)"),
        ("a offset (1m) * 2", "a -(<60> Multiply 2)"),
        ("a offset -(1m) * 2", "(a --<60> Arithmetic(Multiply) 2)"),
        ("a offset --1m * 2", "a -(60 Multiply 2)"),
        ("a offset -1m", "a --60"),
        ("a offset 0 offset 5", "a -5"),
        ("a @ 1.0006 offset 5", "a@1001 -5"),
        ("a @ -1.5", "a@-1500"),
        ("a[5:] @ end() offset 1", "a[5:]@end -1"),
        ("a[5:1] @ start()", "a[5:1]@start"),
        ("a[5] anchored offset 1", "a -1|[5]"),
        ("a smoothed", "a~"),
    ] {
        assert_eq!(shape(query), wanted, "{query}");
    }
}

#[test]
fn a_call_a_group_and_a_match_keep_what_they_are_told() {
    for (query, wanted) in [
        (
            "topk by (a, \"b c\") (2, up)",
            "Top by [\"a\", \"b c\"](2,up)",
        ),
        ("sum(up) without (SUM)", "Sum without [\"SUM\"](up)"),
        ("round(up, 5)", "round(up,5)"),
        ("Sum(up)", "Sum by [](up)"),
        ("{a=\"1\", \"up\"}", "aEqual1,up"),
        ("up{a!~\"b\"}", "aMatchesNotb,up"),
    ] {
        assert_eq!(shape(query), wanted, "{query}");
    }
    let tree = parse("a * on (x, y) group_right (z) b == bool c", Limits::new()).unwrap();
    let Node::Binary(outer) = &tree.root.node else {
        panic!("a comparison")
    };
    assert!(outer.as_number);
    let Node::Binary(inner) = &outer.left.node else {
        panic!("a product")
    };
    assert!(!inner.as_number && inner.matching.on);
    assert_eq!(inner.matching.labels, ["x", "y"]);
    assert_eq!(inner.matching.many, Many::Right);
    assert_eq!(inner.matching.taken, ["z"]);
    assert_eq!(tree.selectors, 3);
}

#[test]
fn each_bound_holds_to_its_last_and_no_further() {
    let read = |query: &str, limits| parse(query, limits).map(|_| ());
    let own = Limits::new();
    assert_eq!(read("up", own.query_bytes(2)), Ok(()));
    assert_eq!(
        read("up", own.query_bytes(1)),
        Err((Kind::TooLong { most: 1 }, 0))
    );
    let two = own.expressions(2);
    assert_eq!(read("a{b=~\"c\",d!~\"e\",f=\"g\"}", two), Ok(()));
    assert_eq!(
        read("a{b=~\"c\",d!~\"e\"} + a{f=~\"g\"}", two),
        Err((Kind::TooManyRegexes { most: 2 }, 24))
    );
    assert_eq!(
        read(
            "label_replace(a{b=~\"c\"},\"d\",\"\",\"e\",\"\")",
            own.expressions(1)
        ),
        Err((Kind::TooManyRegexes { most: 1 }, 35))
    );
    assert_eq!(
        read("a{b=~\"c{999}\"}", own.compiled(64)),
        Err((Kind::RegexTooLarge { most: 64 }, 5))
    );
}

#[test]
fn a_word_that_starts_nothing_here_is_refused_where_it_stands() {
    let refused = |query: &str| parse(query, Limits::new()).map(|_| ()).unwrap_err();
    // A metric may be named `offset`, and no function is.
    assert!(parse("offset", Limits::new()).is_ok());
    assert_eq!(refused("offset (a)"), (Kind::Syntax, 7));
    assert_eq!(refused("a[offset]"), (Kind::Syntax, 2));
    assert_eq!(refused("a offset by"), (Kind::Syntax, 9));
}

#[test]
fn a_query_nests_as_deep_as_it_may_and_no_deeper() {
    let limits = Limits::new().depth(3);
    let deep = |query: &str| parse(query, limits).map(|tree| tree.root.depth);
    for (query, depth) in [
        ("1 + 2 + 3", 3),
        ("((1))", 3),
        ("abs(abs(a))", 3),
        ("sum(sum(a))", 3),
        ("a[5 + 5]", 1),
        ("a[1 + 1 + 1]", 1),
        ("a[(5) + 5]", 1),
        ("- - a", 3),
    ] {
        assert_eq!(deep(query), Ok(depth), "{query}");
    }
    for query in [
        "1 + 2 + 3 + 4",
        "(((1)))",
        "abs(abs(abs(a)))",
        "sum(sum(sum(a)))",
        "- - - a",
        "2 ^ 2 ^ 2 ^ 2",
        "a[1 + 1 + 1 + 1]",
        "a[(((1)))]",
        "a[(1 + 1) + 1 + 1]",
        "a[-(1 + 1) + 1]",
        "a[- - - 1]",
        "a[min_of(1, min_of(1, min_of(1, 1)))]",
    ] {
        let refused = deep(query).map_err(|(kind, _)| kind);
        assert_eq!(refused, Err(Kind::TooDeep { most: 3 }), "{query}");
    }
    // What a length holds is as deep as what was read of it, on either side.
    let limits = Limits::new().depth(4);
    for length in [
        "(1) + 1 + 1",
        "-1 + 1 + 1",
        "1 + (1) + 1",
        "min_of(1, (1)) + 1",
        "min_of((1), 1) + 1",
    ] {
        let held = parse(&format!("a[{length}]"), limits).map(|_| ());
        assert_eq!(held, Ok(()), "{length}");
        let refused = parse(&format!("a[{length} + 1]"), limits).map(|_| ());
        let refused = refused.map_err(|(kind, _)| kind);
        assert_eq!(refused, Err(Kind::TooDeep { most: 4 }), "{length}");
    }
    // No depth of the text is a depth of the stack.
    let nested = "(".repeat(8_000) + "1";
    assert_eq!(
        parse(&nested, Limits::new()).map(|_| ()),
        Err((Kind::TooDeep { most: 128 }, 128))
    );
}
