use super::*;

fn tokens(query: &str) -> Vec<Token> {
    let mut tokens: Vec<Token> = lex(query)
        .unwrap()
        .into_iter()
        .map(|placed| placed.what)
        .collect();
    assert_eq!(tokens.pop(), Some(Token::End));
    tokens
}

fn refused(query: &str) -> Fault {
    lex(query).unwrap_err()
}

fn name(name: &str) -> Token {
    Token::Name(name.to_owned())
}

fn text(text: &str) -> Token {
    Token::Text(text.to_owned())
}

#[test]
fn a_query_is_cut_where_each_token_is() {
    let placed = lex(" sum(a:b) # why\n").unwrap();
    let spans: Vec<(usize, usize)> = placed.iter().map(|it| (it.at, it.end)).collect();
    assert_eq!(spans, [(1, 4), (4, 5), (5, 8), (8, 9), (16, 16)]);
    assert_eq!(placed[0].what, Token::Word("sum"));
    assert_eq!(placed[2].what, name("a:b"));
}

#[test]
fn a_word_is_one_in_any_case_and_a_name_where_it_is_longer() {
    assert_eq!(
        tokens("SUM Unless summed sum.x"),
        [
            Token::Word("sum"),
            Token::Word("unless"),
            name("summed"),
            name("sum.x")
        ]
    );
    assert_eq!(
        tokens("fill fill (1) fill_left"),
        [
            name("fill"),
            Token::Word("fill"),
            Token::Sign("("),
            Token::Number(1.0),
            Token::Sign(")"),
            name("fill_left")
        ]
    );
    assert_eq!(tokens("INF"), [Token::Number(f64::INFINITY)]);
    assert_eq!(tokens("infx"), [name("infx")]);
    // A letter that is none of ASCII's names a metric, and no word.
    assert_eq!(tokens("été.x"), [name("été.x")]);
    assert_eq!(refused("a\u{301}"), (Kind::Syntax, 1));
    assert_eq!(refused("Ⅷ"), (Kind::Syntax, 0));
}

#[test]
fn inside_braces_every_word_is_a_name() {
    assert_eq!(
        tokens("{sum=~\"a\",by!~'b' , on!=`c`,x=\"\"}"),
        [
            Token::Sign("{"),
            name("sum"),
            Token::Sign("=~"),
            text("a"),
            Token::Sign(","),
            name("by"),
            Token::Sign("!~"),
            text("b"),
            Token::Sign(","),
            name("on"),
            Token::Sign("!="),
            text("c"),
            Token::Sign(","),
            name("x"),
            Token::Sign("="),
            text(""),
            Token::Sign("}")
        ]
    );
    for (query, at) in [("{a:b}", 2), ("{1}", 1), ("{a", 2), ("{{", 1), ("{a!b}", 2)] {
        assert_eq!(refused(query), (Kind::Syntax, at), "{query}");
    }
}

#[test]
fn inside_brackets_stand_lengths_alone() {
    assert_eq!(
        tokens("[5m:STEP()]:a"),
        [
            Token::Sign("["),
            Token::Length(300_000),
            Token::Sign(":"),
            Token::Word("step"),
            Token::Sign("("),
            Token::Sign(")"),
            Token::Sign("]"),
            name(":a")
        ]
    );
    assert_eq!(refused("[foo]"), (Kind::Syntax, 1));
    assert_eq!(refused("[sum]"), (Kind::Syntax, 1));
}

#[test]
fn a_number_is_told_from_a_length() {
    assert_eq!(
        tokens("1 1.5e-3 1e+2 0x1e+2 5m 1h30m .5 1e3"),
        [
            Token::Number(1.0),
            Token::Number(0.0015),
            Token::Number(100.0),
            Token::Number(30.0),
            Token::Sign("+"),
            Token::Number(2.0),
            Token::Length(300_000),
            Token::Length(5_400_000),
            Token::Number(0.5),
            Token::Number(1000.0)
        ]
    );
    assert_eq!(tokens("5m-3")[1], Token::Sign("-"));
    for (query, kind) in [
        ("5m1h", Kind::Duration),
        ("300y", Kind::Duration),
        ("5x", Kind::Number),
        ("1e", Kind::Number),
        ("1.2.3", Kind::Number),
        ("0xd.s", Kind::Number),
    ] {
        assert_eq!(refused(query), (kind, 0), "{query}");
    }
}

#[test]
fn an_escape_is_what_go_reads_it_as() {
    assert_eq!(
        tokens(r#""\a\b\f\n\r\t\v\\\"\101\x41\u00e9\U0001F600""#),
        [text("\u{7}\u{8}\u{c}\n\r\t\u{b}\\\"AAé😀")]
    );
    assert_eq!(tokens(r"'\'' '\xc3\xa9'"), [text("'"), text("é")]);
    assert_eq!(tokens("`a\\n\n\"`"), [text("a\\n\n\"")]);
    for query in [
        "\"a",
        "\"a\n\"",
        "\"\\",
        "'\\\"'",
        "\"\\'\"",
        "\"\\q\"",
        "\"\\400\"",
        "\"\\18\"",
        "\"\\x4\"",
        "\"\\x+4\"",
        "\"\\xff\"",
        "\"\\ud800\"",
        "\"\\U00110000\"",
        "`a",
    ] {
        assert_eq!(refused(query), (Kind::Text, 0), "{query}");
    }
}

#[test]
fn a_sign_no_query_has_is_refused() {
    for (query, at) in [
        ("a ! b", 2),
        ("a =~ b", 3),
        ("}", 0),
        ("a ; b", 2),
        ("$", 0),
    ] {
        assert_eq!(refused(query), (Kind::Syntax, at), "{query}");
    }
}
