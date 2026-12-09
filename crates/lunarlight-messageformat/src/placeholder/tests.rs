use lunarlight_testkit::Seeded;

use super::*;

/// A placeholder as a test writes it: what it is written as, what it refers
/// to, its format and its conversion, with `|` between.
fn shown(text: &str, placeholder: &Placeholder) -> String {
    let refers = match &placeholder.kind {
        PlaceholderKind::Named(name) => format!("named:{name}"),
        PlaceholderKind::Positional(place) => format!("positional:{place}"),
        PlaceholderKind::Next(place) => format!("next:{place}"),
        PlaceholderKind::Linked(key) => format!("linked:{key}"),
        PlaceholderKind::Markup(name) => format!("markup:{name}"),
    };
    let conversion = placeholder.conversion.as_deref().unwrap_or("-");
    format!(
        "{}|{refers}|{}|{conversion}",
        &text[placeholder.span.clone()],
        placeholder.format
    )
}

/// The placeholders of `text` in `style`, as [`shown`] writes them.
fn found(style: Style, text: &str) -> Vec<String> {
    let placeholders = style
        .find(text)
        .unwrap_or_else(|error| panic!("{text:?} in {style:?}: {error}"));
    placeholders
        .iter()
        .map(|placeholder| shown(text, placeholder))
        .collect()
}

/// Why `text` is refused in `style`, and where.
fn refused(style: Style, text: &str) -> (&'static str, Span) {
    match style.find(text) {
        Ok(found) => panic!("{text:?} in {style:?} is read as {found:?}"),
        Err(error) => (error.kind(), error.span()),
    }
}

#[test]
fn laravel_takes_a_name_after_a_colon_with_its_case() {
    assert_eq!(
        found(Style::Laravel, "Hello :name, you have :count_new"),
        [":name|named:name||-", ":count_new|named:count_new||-"]
    );
    assert_eq!(
        found(
            Style::Laravel,
            ":ATTRIBUTE and :Attribute and :userName and :UserName"
        ),
        [
            ":ATTRIBUTE|named:attribute|upper|-",
            ":Attribute|named:attribute|first|-",
            ":userName|named:userName||-",
            ":UserName|named:userName|first|-",
        ]
    );
    assert_eq!(
        found(Style::Laravel, ":A :_x :naïve (:x)"),
        [
            ":A|named:a|upper|-",
            ":_x|named:_x||-",
            ":naïve|named:naïve||-",
            ":x|named:x||-",
        ]
    );
}

#[test]
fn a_colon_in_prose_is_no_laravel_placeholder() {
    for text in [
        "Note: done",
        "At 10:30",
        "Class::method",
        "Ratio:1",
        "é:name",
        "a:name",
        ":",
        ": x",
        "::name",
        "{0} none|[1,19] some|[20,*] many",
    ] {
        assert_eq!(found(Style::Laravel, text), Vec::<String>::new(), "{text}");
    }
}

#[test]
fn printf_reads_c_as_gettext_does() {
    assert_eq!(
        found(Style::Printf, "%s and %d, %.2f, %-5d, %lld and %i"),
        [
            "%s|next:1|s|s",
            "%d|next:2|d|d",
            "%.2f|next:3|.2f|f",
            "%-5d|next:4|-5d|d",
            "%lld|next:5|lld|lld",
            "%i|next:6|i|d",
        ]
    );
    assert_eq!(
        found(Style::Printf, "%2$s %1$05.2f %1$'d"),
        [
            "%2$s|positional:2|s|s",
            "%1$05.2f|positional:1|05.2f|f",
            "%1$'d|positional:1|'d|d"
        ]
    );
    assert_eq!(
        found(
            Style::Printf,
            "%u %x %X %o %lf %Lf %C %S %p %n %zu %hhd %Id"
        ),
        [
            "%u|next:1|u|u",
            "%x|next:2|x|u",
            "%X|next:3|X|u",
            "%o|next:4|o|u",
            "%lf|next:5|lf|f",
            "%Lf|next:6|Lf|Lf",
            "%C|next:7|C|lc",
            "%S|next:8|S|ls",
            "%p|next:9|p|p",
            "%n|next:10|n|n",
            "%zu|next:11|zu|zu",
            "%hhd|next:12|hhd|hhd",
            "%Id|next:13|Id|d",
        ]
    );
}

#[test]
fn printf_takes_the_arguments_of_stars_and_macros() {
    assert_eq!(
        found(Style::Printf, "%*d %.*f"),
        ["%*d|next:2|*d|*d", "%.*f|next:4|.*f|.*f"]
    );
    assert_eq!(
        found(Style::Printf, "%1$*2$.*3$f"),
        ["%1$*2$.*3$f|positional:1|*2$.*3$f|*2$.*3$f"]
    );
    assert_eq!(
        found(Style::Printf, "%<PRId64> %<PRIi32> %<PRIxLEAST8>"),
        [
            "%<PRId64>|next:1|<PRId64>|<PRId64>",
            "%<PRIi32>|next:2|<PRIi32>|<PRId32>",
            "%<PRIxLEAST8>|next:3|<PRIxLEAST8>|<PRIuLEAST8>",
        ]
    );
}

#[test]
fn printf_writes_a_percent_without_taking_an_argument() {
    for text in ["100%% sure %%s", "%m failed", "%5% and %-5%", ""] {
        assert_eq!(found(Style::Printf, text), Vec::<String>::new(), "{text}");
    }
}

#[test]
fn a_space_is_a_flag_of_printf() {
    // As C reads them: `% o` and `% s`, which gettext reads alike.
    assert_eq!(found(Style::Printf, "50% off"), ["% o|next:1| o|u"]);
    assert_eq!(found(Style::Printf, "100% sure"), ["% s|next:1| s|s"]);
    assert_eq!(found(Style::Printf, "%1$ off"), ["%1$ o|positional:1| o|u"]);
}

#[test]
fn printf_refuses_what_c_gives_no_meaning() {
    for (text, kind, span) in [
        ("100%", "unterminated", 3..4),
        ("%", "unterminated", 0..1),
        ("%1$", "unterminated", 0..3),
        ("%ll", "unterminated", 0..3),
        ("%y", "unknown_conversion", 0..2),
        ("%ü", "unknown_conversion", 0..3),
        ("%q", "unknown_conversion", 0..2),
        ("%@", "unknown_conversion", 0..2),
        ("%<foo>", "unknown_conversion", 0..6),
        ("%<PRId64", "unterminated", 0..8),
        ("%s %1$s", "mixed_arguments", 3..7),
        ("%1$s %s", "mixed_arguments", 5..7),
        ("%*1$d", "mixed_arguments", 0..5),
        ("%0$d", "bad_position", 0..3),
        ("%1$*0$d", "bad_position", 0..6),
        ("%1025$d", "too_large", 0..6),
        ("%99999999999999999999999$d", "too_large", 0..25),
    ] {
        assert_eq!(refused(Style::Printf, text), (kind, span), "{text}");
    }
}

#[test]
fn apple_adds_objects_variables_and_its_own_letters() {
    assert_eq!(
        found(Style::Apple, "%@ has %lld files, %qd, %D %U %O"),
        [
            "%@|next:1|@|@",
            "%lld|next:2|lld|lld",
            "%qd|next:3|qd|lld",
            "%D|next:4|D|d",
            "%U|next:5|U|u",
            "%O|next:6|O|u",
        ]
    );
}

#[test]
fn apple_reads_the_variables_of_a_stringsdict() {
    assert_eq!(
        found(Style::Apple, "%#@files@ in %#@folders@"),
        [
            "%#@files@|next:1|#@files@|#@files@",
            "%#@folders@|next:2|#@folders@|#@folders@"
        ]
    );
    assert_eq!(
        found(Style::Apple, "%2$#@folders@ hold %1$#@files@"),
        [
            "%2$#@folders@|positional:2|#@folders@|#@folders@",
            "%1$#@files@|positional:1|#@files@|#@files@"
        ]
    );
    for (text, kind, span) in [
        ("%#@files", "unterminated", 0..8),
        ("%#@@", "empty_name", 0..4),
        ("%m", "unknown_conversion", 0..2),
        ("%<PRId64>", "unknown_conversion", 0..2),
        ("%@ %1$@", "mixed_arguments", 3..7),
    ] {
        assert_eq!(refused(Style::Apple, text), (kind, span), "{text}");
    }
}

#[test]
fn python_percent_reads_keys_and_the_order_of_a_tuple() {
    assert_eq!(
        found(Style::PythonPercent, "%s, %5.2f, %r and %x"),
        [
            "%s|next:0|s|s",
            "%5.2f|next:1|5.2f|f",
            "%r|next:2|r|s",
            "%x|next:3|x|d"
        ]
    );
    assert_eq!(
        found(
            Style::PythonPercent,
            "%(name)s has %(count)d, %(a(b)c)-5s, %()s %%"
        ),
        [
            "%(name)s|named:name|s|s",
            "%(count)d|named:count|d|d",
            "%(a(b)c)-5s|named:a(b)c|-5s|s",
            "%()s|named:|s|s",
        ]
    );
    assert_eq!(
        found(Style::PythonPercent, "%*d %.*f %ld"),
        ["%*d|next:1|*d|*d", "%.*f|next:3|.*f|.*f", "%ld|next:4|ld|d"]
    );
    for (text, kind, span) in [
        ("%(name", "unterminated", 0..6),
        ("%(a)", "unterminated", 0..4),
        ("%", "unterminated", 0..1),
        ("%5%", "unknown_conversion", 0..3),
        ("%(a)%", "unknown_conversion", 0..5),
        ("%lls", "unknown_conversion", 0..3),
        ("%(a)s %s", "mixed_arguments", 6..8),
        ("%s %(a)s", "mixed_arguments", 3..8),
        ("%(a)*d", "mixed_arguments", 0..6),
        ("%1$s", "unknown_conversion", 0..3),
    ] {
        assert_eq!(refused(Style::PythonPercent, text), (kind, span), "{text}");
    }
}

#[test]
fn android_reads_java_after_the_resource_compiler() {
    assert_eq!(
        found(
            Style::Android,
            "Hello, <b>%1$s</b>! %2$d new, %3$,.2f, %4$tY, %5$S"
        ),
        [
            "%1$s|positional:1|s|s",
            "%2$d|positional:2|d|d",
            "%3$,.2f|positional:3|,.2f|f",
            "%4$tY|positional:4|tY|t",
            "%5$S|positional:5|S|s",
        ]
    );
    assert_eq!(found(Style::Android, "%d%% done%n"), ["%d|next:1|d|d"]);
    assert_eq!(found(Style::Android, "%-5% %5%"), Vec::<String>::new());
}

#[test]
fn android_takes_each_conversion_as_its_type() {
    for (text, conversion) in [
        ("%s", "s"),
        ("%S", "s"),
        ("%b", "b"),
        ("%h", "h"),
        ("%c", "c"),
        ("%d", "d"),
        ("%o", "d"),
        ("%X", "d"),
        ("%e", "f"),
        ("%f", "f"),
        ("%G", "f"),
        ("%a", "f"),
        ("%Tz", "t"),
    ] {
        let found = Style::Android.find(text).unwrap();
        assert_eq!(found[0].conversion.as_deref(), Some(conversion), "{text}");
    }
}

#[test]
fn android_reads_its_escapes_quotes_and_spaces_where_they_are_written() {
    assert_eq!(found(Style::Android, "\\u0025s"), ["\\u0025s|next:1|s|s"]);
    assert_eq!(found(Style::Android, "\\%d"), ["\\%d|next:1|d|d"]);
    assert_eq!(found(Style::Android, "\\\\%d"), ["%d|next:1|d|d"]);
    assert_eq!(
        found(Style::Android, "%\\u0031$s"),
        ["%\\u0031$s|positional:1|s|s"]
    );
    assert_eq!(found(Style::Android, "\"%s\" and \\'"), ["%s|next:1|s|s"]);
    assert_eq!(found(Style::Android, "%\"s\""), ["%\"s|next:1|s|s"]);
    assert_eq!(found(Style::Android, "%  d"), ["%  d|next:1|  d|d"]);
    assert_eq!(
        found(Style::Android, "100\\%% \\n\\t\\@\\?"),
        Vec::<String>::new()
    );
    assert_eq!(found(Style::Android, "trailing \\"), Vec::<String>::new());
}

#[test]
fn android_refuses_what_the_resource_compiler_or_java_does() {
    for (text, kind, span) in [
        ("%1$s %s", "not_positional", 5..7),
        ("%s and %d", "not_positional", 0..2),
        ("%s %<s", "not_positional", 3..5),
        ("%<s", "not_positional", 0..2),
        ("%0$s", "bad_position", 0..3),
        ("%1025$s", "too_large", 0..6),
        ("%y", "unknown_conversion", 0..2),
        ("%i", "unknown_conversion", 0..2),
        ("%.f", "unknown_conversion", 0..2),
        ("%tq", "unknown_conversion", 0..3),
        ("%t", "unterminated", 0..2),
        ("%", "unterminated", 0..1),
        ("%1$", "unterminated", 0..3),
        ("\\u00", "bad_escape", 0..4),
        ("\\u00zz", "bad_escape", 0..5),
        ("\\uD800", "bad_escape", 0..6),
    ] {
        assert_eq!(refused(Style::Android, text), (kind, span), "{text}");
    }
    assert_eq!(
        found(Style::Android, "%1$s and %1$s"),
        ["%1$s|positional:1|s|s", "%1$s|positional:1|s|s"]
    );
}

#[test]
fn mustache_reads_values_sections_and_partials() {
    assert_eq!(
        found(
            Style::Mustache,
            "Hi {{ user }} and {{{html}}} and {{& raw }}"
        ),
        [
            "{{ user }}|named:user||-",
            "{{{html}}}|named:html|{|&",
            "{{& raw }}|named:raw|&|&",
        ]
    );
    assert_eq!(
        found(
            Style::Mustache,
            "{{#items}}{{name}}{{/items}}{{^items}}none{{/items}}{{> footer}}{{! a note }}"
        ),
        [
            "{{#items}}|named:items|#|#",
            "{{name}}|named:name||-",
            "{{/items}}|named:items|/|/",
            "{{^items}}|named:items|^|^",
            "{{/items}}|named:items|/|/",
            "{{> footer}}|named:footer|>|>",
        ]
    );
    for text in ["{ x }", "}}", "{x}", "a } b {"] {
        assert_eq!(found(Style::Mustache, text), Vec::<String>::new(), "{text}");
    }
    for (text, kind, span) in [
        ("{{name", "unterminated", 0..6),
        ("{{{name}}", "unterminated", 0..9),
        ("{{}}", "empty_name", 0..4),
        ("{{ }}", "empty_name", 0..5),
        ("{{#}}", "empty_name", 0..5),
        ("{{=<% %>=}}", "set_delimiters", 0..11),
    ] {
        assert_eq!(refused(Style::Mustache, text), (kind, span), "{text}");
    }
}

#[test]
fn i18next_reads_values_formats_and_nestings() {
    assert_eq!(
        found(Style::I18next, "Hi {{ user }} and {{-html}}"),
        ["{{ user }}|named:user||-", "{{-html}}|named:html|-|-"]
    );
    assert_eq!(
        found(
            Style::I18next,
            "{{val, number(minimumFractionDigits: 2)}} {{text, uppercase, lowercase}} {{- x, number}}"
        ),
        [
            "{{val, number(minimumFractionDigits: 2)}}|named:val|number(minimumFractionDigits: 2)|number",
            "{{text, uppercase, lowercase}}|named:text|uppercase, lowercase|uppercase,lowercase",
            "{{- x, number}}|named:x|- number|number",
        ]
    );
    assert_eq!(
        found(
            Style::I18next,
            "$t(common.save) and $t(key, {\"count\": {{count}} })"
        ),
        [
            "$t(common.save)|linked:common.save||-",
            "$t(key, {\"count\": {{count}} })|linked:key|{\"count\": {{count}} }|-",
            "{{count}}|named:count||-",
        ]
    );
    for (text, kind, span) in [
        ("{{a", "unterminated", 0..3),
        ("$t(a", "unterminated", 0..4),
        ("$t(a(b)", "unterminated", 0..7),
        ("{{}}", "empty_name", 0..4),
        ("{{ , number}}", "empty_name", 0..13),
        ("$t()", "empty_name", 0..4),
    ] {
        assert_eq!(refused(Style::I18next, text), (kind, span), "{text}");
    }
}

#[test]
fn vue_i18n_reads_names_lists_literals_and_links() {
    assert_eq!(
        found(
            Style::VueI18n,
            "{name} and {0} and { spaced } and %{legacy} and {a-b$}"
        ),
        [
            "{name}|named:name||-",
            "{0}|positional:0||-",
            "{ spaced }|named:spaced||-",
            "%{legacy}|named:legacy|%|-",
            "{a-b$}|named:a-b$||-",
        ]
    );
    assert_eq!(
        found(
            Style::VueI18n,
            "See @:common.save. Or @.lower:name and @:{'key with space'} {'@'} {'it\\'s'}"
        ),
        [
            "@:common.save|linked:common.save||-",
            "@.lower:name|linked:name|lower|-",
            "@:{'key with space'}|linked:key with space||-",
        ]
    );
    for text in ["mail@example.com", "@.x", "a | b", "@", "100% sure"] {
        assert_eq!(found(Style::VueI18n, text), Vec::<String>::new(), "{text}");
    }
    for (text, kind, span) in [
        ("{ unclosed", "unterminated", 0..10),
        ("{}", "empty_name", 0..2),
        ("{ }", "empty_name", 0..3),
        ("a } b", "unmatched_brace", 2..3),
        ("{a b}", "bad_name", 0..4),
        ("{a{b}}", "bad_name", 0..3),
        ("{-1}", "bad_name", 0..2),
        ("{é}", "bad_name", 0..3),
        ("{'a", "unterminated", 0..3),
        ("{'a' b}", "bad_name", 0..6),
        ("@:", "empty_name", 0..2),
        ("@:.", "empty_name", 0..2),
        ("@.:x", "empty_name", 0..3),
        ("@:{name}", "bad_name", 0..8),
        ("{1025}", "too_large", 0..5),
    ] {
        assert_eq!(refused(Style::VueI18n, text), (kind, span), "{text}");
    }
}

#[test]
fn python_brace_reads_fields_as_cpython_does() {
    assert_eq!(
        found(Style::PythonBrace, "{0} of {total}"),
        ["{0}|positional:0||-", "{total}|named:total||-"]
    );
    assert_eq!(
        found(Style::PythonBrace, "{} and {}"),
        ["{}|next:0||-", "{}|next:1||-"]
    );
    assert_eq!(
        found(
            Style::PythonBrace,
            "{user.name!r:>{width}} {0[1]} {0[}]} {a:%Y-%m-%d}"
        ),
        [
            "{user.name!r:>{width}}|named:user|.name!r:>{width}|.name!r",
            "{width}|named:width||-",
            "{0[1]}|positional:0|[1]|[1]",
            "{0[}]}|positional:0|[}]|[}]",
            "{a:%Y-%m-%d}|named:a|:%Y-%m-%d|-",
        ]
    );
    assert_eq!(
        found(Style::PythonBrace, "{:{}} {}"),
        ["{:{}}|next:0|:{}|-", "{}|next:1||-", "{}|next:2||-"]
    );
    assert_eq!(
        found(Style::PythonBrace, "{ } {0]} {.x} {!s} {{x}} }} {{"),
        [
            "{ }|named: ||-",
            "{0]}|named:0]||-",
            "{.x}|next:0|.x|.x",
            "{!s}|next:1|!s|!s",
        ]
    );
}

#[test]
fn python_brace_refuses_what_python_does() {
    for (text, kind, span) in [
        ("{a", "unterminated", 0..2),
        ("{", "unterminated", 0..1),
        ("{0[", "unterminated", 0..3),
        ("{a:{b}", "unterminated", 0..6),
        ("{a!}", "unterminated", 0..4),
        ("{a!", "unterminated", 0..3),
        ("}", "unmatched_brace", 0..1),
        ("{a}}", "unmatched_brace", 3..4),
        ("{a{b}", "bad_name", 0..3),
        ("{a.}", "bad_name", 0..4),
        ("{a[b]c}", "bad_name", 0..7),
        ("{a!x}", "unknown_conversion", 0..4),
        ("{a!rr}", "unknown_conversion", 0..5),
        ("{a:{b:{c}}}", "too_deep", 3..10),
        ("{a:{b:{{}}}}", "too_deep", 3..11),
        ("{} {0}", "mixed_arguments", 3..6),
        ("{0} {}", "mixed_arguments", 4..6),
        ("{1025}", "too_large", 0..6),
    ] {
        assert_eq!(refused(Style::PythonBrace, text), (kind, span), "{text}");
    }
}

#[test]
fn icu_answers_each_argument_and_the_number_of_a_plural() {
    let text =
        "{count, plural, offset:1 =0 {No <b>files</b>} one {# file of {name}} other {# files}}";
    assert_eq!(
        found(Style::Icu, text),
        [
            format!("{text}|named:count|plural, offset:1|plural"),
            "#|named:count|#|number".to_owned(),
            "{name}|named:name||-".to_owned(),
            "#|named:count|#|number".to_owned(),
        ]
    );
    assert_eq!(
        found(Style::Icu, "Hi {user_name}, :x"),
        ["{user_name}|named:user_name||-"]
    );
    assert_eq!(
        found(Style::Icu, "{0} of {1, number, ::currency/EUR} {01}"),
        [
            "{0}|positional:0||-",
            "{1, number, ::currency/EUR}|positional:1|number, ::currency/EUR|number",
            "{01}|named:01||-",
        ]
    );
    let select = "{g, select, f {she} other {they}}";
    assert_eq!(
        found(Style::Icu, &format!("{{d, date, short}} {select}")),
        [
            "{d, date, short}|named:d|date, short|date".to_owned(),
            format!("{select}|named:g|select|select"),
        ]
    );
    assert_eq!(refused(Style::Icu, "Hello {name"), ("syntax_error", 11..11));
}

#[test]
fn mf2_answers_its_expressions_and_its_markup() {
    let text = ".input {$count :number}\n.match $count\none {{{#link}One{/link} {$count}{#br/}}}\n* {{{$count} items}}";
    assert_eq!(
        found(Style::Mf2, text),
        [
            "{#link}|markup:link|#|open",
            "{/link}|markup:link|/|close",
            "{$count}|named:count||-",
            "{#br/}|markup:br|#/|standalone",
            "{$count}|named:count||-",
        ]
    );
    assert_eq!(
        found(Style::Mf2, "Hi {|there|} {:datetime}"),
        Vec::<String>::new()
    );
    assert_eq!(
        found(
            Style::Mf2,
            "Hello {$name :string} {$n :number minimumFractionDigits=2 @a}"
        ),
        [
            "{$name :string}|named:name|:string|string",
            "{$n :number minimumFractionDigits=2 @a}|named:n|:number minimumFractionDigits=2 @a|number",
        ]
    );
    assert_eq!(refused(Style::Mf2, "Hello {$name").0, "syntax_error");
}

#[test]
fn a_message_past_the_bounds_is_refused() {
    let long = "a".repeat(MOST_BYTES + 1);
    for style in Style::ALL {
        assert_eq!(
            refused(style, &long),
            ("too_long", 0..MOST_BYTES + 1),
            "{style:?}"
        );
    }
    let most = ":a ".repeat(MOST_PLACEHOLDERS);
    assert_eq!(Style::Laravel.find(&most).unwrap().len(), MOST_PLACEHOLDERS);
    let past = format!("{most}:b");
    let at = most.len();
    assert_eq!(refused(Style::Laravel, &past), ("too_many", at..at + 2));
}

#[test]
fn each_syntax_is_found_by_its_name() {
    for style in Style::ALL {
        assert_eq!(Style::named(style.name()), Some(style));
    }
    assert_eq!(Style::named("Printf"), None);
    let kinds = [
        PlaceholderKind::Named(String::new()),
        PlaceholderKind::Positional(0),
        PlaceholderKind::Next(0),
        PlaceholderKind::Linked(String::new()),
        PlaceholderKind::Markup(String::new()),
    ];
    let names: Vec<_> = kinds.iter().map(PlaceholderKind::name).collect();
    assert_eq!(names, ["named", "positional", "next", "linked", "markup"]);
}

#[test]
fn every_refusal_says_why_where() {
    let error = PlaceholderError {
        reason: PlaceholderErrorKind::Unterminated,
        span: 3..5,
    };
    assert_eq!(
        error.to_string(),
        "the placeholder is not closed (at byte 3)"
    );
    assert_eq!(error.reason(), PlaceholderErrorKind::Unterminated);
    let kinds = [
        (
            PlaceholderErrorKind::TooLong,
            "too_long",
            "the message is longer than 65536 bytes",
        ),
        (
            PlaceholderErrorKind::TooMany,
            "too_many",
            "the message has more than 1024 placeholders",
        ),
        (
            PlaceholderErrorKind::TooLarge,
            "too_large",
            "the placeholder names an argument past 1024",
        ),
        (
            PlaceholderErrorKind::Unterminated,
            "unterminated",
            "the placeholder is not closed",
        ),
        (
            PlaceholderErrorKind::UnknownConversion,
            "unknown_conversion",
            "the placeholder ends in no conversion its syntax has",
        ),
        (
            PlaceholderErrorKind::MixedArguments,
            "mixed_arguments",
            "the message takes arguments both by their place and in their order or by name",
        ),
        (
            PlaceholderErrorKind::NotPositional,
            "not_positional",
            "the string takes more than one argument, and not each by its place",
        ),
        (
            PlaceholderErrorKind::BadPosition,
            "bad_position",
            "the placeholder names argument 0, and the first is 1",
        ),
        (
            PlaceholderErrorKind::EmptyName,
            "empty_name",
            "the placeholder names nothing",
        ),
        (
            PlaceholderErrorKind::BadName,
            "bad_name",
            "the placeholder has a character no name may have",
        ),
        (
            PlaceholderErrorKind::BadEscape,
            "bad_escape",
            "the escape is not one the syntax has",
        ),
        (
            PlaceholderErrorKind::UnmatchedBrace,
            "unmatched_brace",
            "the brace closes nothing",
        ),
        (
            PlaceholderErrorKind::SetDelimiters,
            "set_delimiters",
            "the template changes its delimiters",
        ),
        (
            PlaceholderErrorKind::TooDeep,
            "too_deep",
            "the placeholder is within others deeper than the syntax reads",
        ),
        (
            PlaceholderErrorKind::Message(crate::ErrorKind::TooDeep),
            "too_deep",
            "there are over 32 messages within each other",
        ),
    ];
    for (kind, name, words) in kinds {
        assert_eq!((kind.name(), kind.to_string()), (name, words.to_owned()));
    }
}

/// What `compare` finds, each as its kind, what it refers to and the text
/// of its place in the message it is in.
fn mismatches(style: Style, source: &str, translation: &str) -> Vec<String> {
    let asked = style.find(source).unwrap();
    let given = style.find(translation).unwrap();
    compare(&asked, &given)
        .iter()
        .map(|mismatch| {
            let text = if mismatch.kind == MismatchKind::Missing {
                source
            } else {
                translation
            };
            format!(
                "{} {:?} {}",
                mismatch.kind.name(),
                mismatch.placeholder,
                &text[mismatch.span.clone()]
            )
        })
        .collect()
}

#[test]
fn a_translation_keeps_its_sources_arguments_in_any_order() {
    assert_eq!(
        mismatches(Style::Printf, "%s has %d", "%2$d van %1$s"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::PythonBrace, "{} {}", "{1} {0}"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::Printf, "%s has %d", "%s heeft %s"),
        ["other_conversion Positional(2) %s"]
    );
    assert_eq!(
        mismatches(
            Style::Laravel,
            "You have :count invoice",
            "Je hebt :n factuur"
        ),
        ["missing Named(\"count\") :count", "unknown Named(\"n\") :n"]
    );
    assert_eq!(
        mismatches(Style::Laravel, ":name and :Name", ":NAME"),
        ["other_count Named(\"name\") :NAME"]
    );
    assert_eq!(
        mismatches(Style::Printf, "%1$s %2$s %3$s", "%3$s"),
        ["missing Positional(1) %1$s", "missing Positional(2) %2$s"]
    );
    assert_eq!(
        mismatches(Style::Mustache, "{{#a}}x{{/a}}", "{{a}}"),
        ["other_conversion Named(\"a\") {{a}}"]
    );
    assert_eq!(
        mismatches(Style::VueI18n, "@:name", "{name}"),
        [
            "missing Linked(\"name\") @:name",
            "unknown Named(\"name\") {name}"
        ]
    );
    assert_eq!(
        mismatches(Style::Mf2, "{#b}x{/b}", "{#b}x"),
        ["other_conversion Markup(\"b\") {#b}"]
    );
}

/// What a message of each syntax is made of: words, space, characters past
/// ASCII, what its syntax gives a meaning, and its placeholders.
fn pieces(style: Style) -> &'static [&'static str] {
    match style {
        Style::Icu => &[
            "word ",
            " ",
            "é",
            "{name}",
            "{0}",
            "{n, number}",
            "{d, date, short}",
            "'{'",
            "''",
            "{n, plural, one {# x} other {# y}}",
            "{g, select, f {she} other {{name}}}",
        ],
        Style::Mf2 => &[
            "word ",
            " ",
            "é",
            "{$name}",
            "{$n :number}",
            "{#b}",
            "{/b}",
            "{#br/}",
            "{|lit|}",
            "\\{",
            "{$x :string @a}",
        ],
        Style::Laravel => &[
            "word", " ", ":name", " :NAME", " :Name", "10:30", "::x", ":", "é", "_", "(:a)",
        ],
        Style::Mustache => &[
            "word",
            " ",
            "{{name}}",
            "{{{raw}}}",
            "{{#s}}",
            "{{/s}}",
            "{{^s}}",
            "{{! c }}",
            "{{> p}}",
            "{",
            "}",
            "é",
        ],
        Style::I18next => &[
            "word",
            " ",
            "{{name}}",
            "{{- raw}}",
            "{{v, number}}",
            "$t(key)",
            "$t(k, {\"a\": 1})",
            "{",
            "}",
            "(",
            ")",
            "é",
        ],
        Style::VueI18n => &[
            "word",
            " ",
            "{name}",
            "{0}",
            "{ s }",
            "%{m}",
            "{'@'}",
            "@:key.x",
            "@.lower:k",
            ". ",
            "@",
            "|",
            "é",
            "@:{'k k'}",
        ],
        Style::Printf => &[
            "word",
            " ",
            "%s",
            "%d",
            "%05.2f",
            "%%",
            "%lld",
            "%*d",
            "%<PRId64>",
            "%m",
            "é",
        ],
        Style::Android => &[
            "word", " ", "%1$s", "%2$d", "%3$,.2f", "%%", "%n", "\\'", "\\\"", "\"", "\\u0025",
            "\\n", "  ", "%4$tY", "é",
        ],
        Style::Apple => &[
            "word",
            " ",
            "%@",
            "%d",
            "%lld",
            "%qd",
            "%#@files@",
            "%%",
            "%.2f",
            "é",
            "%s",
        ],
        Style::PythonPercent => &[
            "word",
            " ",
            "%s",
            "%d",
            "%5.2f",
            "%%",
            "%r",
            "%*d",
            "%(a(b)c)s",
            "é",
        ],
        Style::PythonBrace => &[
            "word",
            " ",
            "{}",
            "{name}",
            "{a.b[c]!r:>10}",
            "{{",
            "}}",
            "{x:{y}}",
            "{v:%Y}",
            "é",
        ],
    }
}

/// A message of `style` made of up to twelve of its pieces.
fn message(style: Style, seeded: &mut Seeded) -> String {
    let pieces = pieces(style);
    let count = seeded.below(13);
    (0..count)
        .map(|_| pieces[seeded.below(pieces.len())])
        .collect()
}

/// Whether two placeholders refer to the same, a `Next` to any `Next`: a
/// placeholder read alone is the first in its order.
fn alike(one: &PlaceholderKind, other: &PlaceholderKind) -> bool {
    matches!(
        (one, other),
        (PlaceholderKind::Next(_), PlaceholderKind::Next(_))
    ) || one == other
}

/// Holds what is found in `text` to what the module says of it.
fn held(style: Style, text: &str, placeholders: &[Placeholder]) {
    let mut start = 0;
    let mut ends: Vec<usize> = Vec::new();
    for placeholder in placeholders {
        let span = placeholder.span.clone();
        assert!(
            span.start < span.end && span.end <= text.len(),
            "{text:?}: {span:?}"
        );
        assert!(text.is_char_boundary(span.start) && text.is_char_boundary(span.end));
        assert!(span.start >= start, "{text:?}: out of order at {span:?}");
        start = span.start;
        // Each lies after the ones before it, or within one that holds it.
        ends.retain(|end| *end > span.start);
        assert!(
            ends.iter().all(|end| span.end <= *end),
            "{text:?}: {span:?} overlaps"
        );
        ends.push(span.end);
        let written = &text[span];
        if style == Style::Icu && written == "#" {
            continue;
        }
        let again = style
            .find(written)
            .unwrap_or_else(|error| panic!("{written:?} of {text:?}: {error}"));
        let first = &again[0];
        assert_eq!(first.span, 0..written.len(), "{written:?} of {text:?}");
        assert!(
            alike(&first.kind, &placeholder.kind),
            "{written:?} of {text:?}"
        );
        assert_eq!(first.format, placeholder.format, "{written:?} of {text:?}");
        assert_eq!(
            first.conversion, placeholder.conversion,
            "{written:?} of {text:?}"
        );
    }
    assert_eq!(compare(placeholders, placeholders), Vec::new(), "{text:?}");
}

/// Holds a refusal of `text` to its place.
fn placed(text: &str, error: &PlaceholderError) {
    let span = error.span();
    assert!(
        span.start <= span.end && span.end <= text.len(),
        "{text:?}: {span:?}"
    );
    assert!(text.is_char_boundary(span.start) && text.is_char_boundary(span.end));
    assert!(!error.kind().is_empty() && !error.to_string().is_empty());
}

#[test]
fn a_placeholder_reads_back_as_itself_from_its_own_bytes() {
    let mut seeded = Seeded::new(17);
    for style in Style::ALL {
        let mut read = 0_usize;
        for _ in 0..2000 {
            let text = message(style, &mut seeded);
            match style.find(&text) {
                Ok(placeholders) => {
                    read += usize::from(!placeholders.is_empty());
                    held(style, &text, &placeholders);
                }
                Err(error) => placed(&text, &error),
            }
        }
        assert!(
            read > 200,
            "{style:?} read only {read} messages with placeholders"
        );
    }
}

#[test]
fn any_text_is_read_or_refused_at_a_place() {
    const CHARACTERS: [&str; 24] = [
        "%", "{", "}", ":", "@", "$", "#", "!", "(", ")", "[", "]", ".", "'", "\"", "\\", "u", "0",
        "1", "s", "a", " ", "é", "€",
    ];
    let mut seeded = Seeded::new(29);
    for _ in 0..20_000 {
        let length = seeded.below(16);
        let text: String = (0..length)
            .map(|_| CHARACTERS[seeded.below(CHARACTERS.len())])
            .collect();
        for style in Style::ALL {
            match style.find(&text) {
                Ok(placeholders) => held(style, &text, &placeholders),
                Err(error) => placed(&text, &error),
            }
        }
    }
}
