use std::fmt::Write;

use crate::testing::read;
use crate::{Message, Syntax};

#[track_caller]
fn all(cases: &[(&str, &str)]) {
    let mut wrong = String::new();
    for (text, expected) in cases {
        let found = read(text, Syntax::One);
        if found != *expected {
            write!(wrong, "\n{text}\n  expected {expected}\n  found    {found}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn an_argument_is_the_function_that_formats_it() {
    all(&[
        ("", ""),
        ("Hi { name }!", r#""Hi "[$name]"!""#),
        ("{0}{_a1}", "[$0][$_a1]"),
        ("{n, number}", "[$n:number]"),
        ("{n,NUMBER,integer}", "[$n:integer]"),
        ("{n, number , percent }", "[$n:percent]"),
        ("{n, number, #,##0}", r##"[$n:icu:number style="#,##0"]"##),
        ("{d, date}{d, date, medium}", "[$d:date][$d:date]"),
        ("{d, date, short}", r#"[$d:date length="short"]"#),
        ("{d, date, long}", r#"[$d:date length="long"]"#),
        (
            "{d, date, full}",
            r#"[$d:date fields="year-month-day-weekday" length="long"]"#,
        ),
        ("{t, time, short}", "[$t:time]"),
        (
            "{t, time}{t, time, medium}",
            r#"[$t:time precision="second"][$t:time precision="second"]"#,
        ),
        ("{n, spellout}", r#"[$n:icu:spellout style=""]"#),
        (
            "{d, date, yyyy '}' {} 'at' HH}.",
            r#"[$d:icu:date style="yyyy '}' {} 'at' HH"]".""#,
        ),
        (
            "{d, date, yyyy '{' HH}.",
            r#"[$d:icu:date style="yyyy '{' HH"]".""#,
        ),
        ("{d, date, {a'}'b}}.", r#"[$d:icu:date style="{a'}'b}"]".""#),
    ]);
}

#[test]
fn an_apostrophe_quotes_what_would_not_be_text() {
    all(&[
        ("It's '' {a}'s", r#""It's ' "[$a]"'s""#),
        ("l'{a}", r#""l{a}""#),
        ("'{a}' '}b'' c'", r#""{a} }b' c""#),
        ("'{a}'''' '{a}", r#""{a}'' "[$a]"#),
        ("'# #", r#""'# #""#),
        ("a } b", r#""a } b""#),
        (
            "{n, plural, other {'#' # '}' {m, select, other {#'#}}}}",
            r##"<[$n:number] *:"# "[$n:number]" } "<[$m:string] *:"#'#">>"##,
        ),
    ]);
}

#[test]
fn a_plural_is_chosen_by_its_number() {
    all(&[
        (
            "{n, plural, =0 {none} one{#}=1.50{x} other {{n}}}",
            r#"<[$n:number] 0:"none" one:[$n:number] 1.5:"x" *:[$n]>"#,
        ),
        (
            "{n, selectordinal, =-1{a} other {#th}}",
            r#"<[$n:number select="ordinal"] -1:"a" *:[$n:number]"th">"#,
        ),
        (
            "{n, plural, offset:0 other {#}}",
            "<[$n:number] *:[$n:number]>",
        ),
        (
            "{n, plural, offset: 99 =1 {a} one {#} other {b}}",
            r#"<[$n:number select="exact"][$n:offset subtract="99"] 1 *:"a" * one:[$n:offset subtract="99"] * *:"b">"#,
        ),
        (
            "{n, selectordinal, offset:1 other {#}}",
            r#"<[$n:number select="exact"][$n:offset subtract="1" select="ordinal"] * *:[$n:offset subtract="1"]>"#,
        ),
        ("{s, select, a {1} other {}}", r#"<[$s:string] a:"1" *:>"#),
    ]);
}

#[test]
fn an_error_says_where_and_reading_goes_on_after_it() {
    all(&[
        ("{", "syntax_error 1..1"),
        ("{}", "syntax_error 1..2"),
        ("{a.b}", "syntax_error 2..3"),
        (
            "{a {b} c} {} {d",
            "syntax_error 3..4, syntax_error 11..12, syntax_error 15..15",
        ),
        ("{a,}", "syntax_error 3..4"),
        ("{a, number", "syntax_error 10..10"),
        ("{a, number, x", "syntax_error 13..13"),
        ("{a, number ! }", "syntax_error 11..12"),
        ("{a, choice, 0#a}", "syntax_error 4..10"),
        ("{a, plural}", "syntax_error 10..11"),
        ("{a, plural, offset:x other {}}", "syntax_error 19..20"),
        ("{a, plural, offset:100 other {}}", "syntax_error 19..20"),
        ("{a, plural, =x {} other {}}", "syntax_error 13..14"),
        ("{a, plural, =01 {} other {}}", "syntax_error 13..14"),
        ("{a, select, =1 {} other {}}", "syntax_error 12..13"),
        ("{a, select, b other {}}", "syntax_error 14..15"),
        ("{a, select, other {b}", "syntax_error 21..21"),
        ("{a, select, x {{b, select, x {", "syntax_error 30..30"),
        (
            "{a, select, x {{}} other {{b!}}}",
            "syntax_error 16..17, syntax_error 28..29",
        ),
        ("{a, select, b {}}", "missing_fallback_variant 0..17"),
        ("{a, select,}", "missing_fallback_variant 0..12"),
        (
            "{a, plural, one {{b, select,}} =1 {} =1.0 {} other {}}",
            "missing_fallback_variant 17..29, duplicate_variant 37..44",
        ),
    ]);
}

#[test]
fn messages_within_each_other_are_read_to_a_depth() {
    let deep = |depth: usize| {
        let (open, close) = ("{a, select, other {", "}}");
        format!("{}x{}", open.repeat(depth), close.repeat(depth))
    };
    assert!(Message::parse(&deep(Message::MOST_DEPTH), Syntax::One).is_ok());
    let found = read(&deep(Message::MOST_DEPTH + 1), Syntax::One);
    assert_eq!(found, "too_deep 620..626");
}
