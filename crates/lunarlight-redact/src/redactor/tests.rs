use lunarlight_testkit::named as fired;
use serde_json::json;

use super::*;
use crate::testing::{joined, known, looks, pairs, taken};

mod field;
mod named;
mod references;

fn standard() -> Redactor {
    Redactor::builder().build().unwrap()
}

fn cleaned(redactor: &Redactor, mut value: Value) -> Value {
    redactor.value(&mut value).unwrap();
    let once = value.clone();
    redactor.value(&mut value).unwrap();
    assert_eq!(value, once, "redacting twice is redacting once");
    value
}

#[test]
fn text_with_nothing_to_remove_is_borrowed() {
    assert!(matches!(
        standard().text("an ordinary line"),
        Cow::Borrowed("an ordinary line")
    ));
}

#[test]
fn everything_that_ships_is_on_unless_it_is_replaced() {
    let text = joined("Authorization: Bearer ab<>c, db://u:p@h");
    assert_eq!(
        standard().text(&text),
        "Authorization: [REDACTED] db://[REDACTED]@h"
    );
    let only = Redactor::builder()
        .shapes(vec![Shape::new("ours", "db").unwrap()])
        .keys(Keys::none().named(&["pin"]))
        .known(known(&["Bearer"]))
        .marker("<gone>")
        .build()
        .unwrap();
    assert_eq!(
        only.text(&text),
        "Authorization: <gone> abc, <gone>://u:p@h"
    );
    assert_eq!(
        cleaned(&only, json!({ "pin": 1, "token": 2 })),
        json!({ "pin": "<gone>", "token": 2 })
    );
}

#[test]
fn a_secret_in_a_urls_path_goes_and_the_url_around_it_stays() {
    let secret = joined("n0tAr3al<>Sec4etF0rAnyW3bh00k");
    let line = joined("posted to https://hooks.sl<>ack.com/services/T0ABCDEFG/B0ABCDEFG/")
        + &secret
        + " and /password/reset/"
        + &secret
        + "?email=a";
    let mut report = Report::default();
    assert_eq!(
        standard().text_reported(&line, &mut report),
        joined(
            "posted to https://hooks.sl<>ack.com/services/T0ABCDEFG/B0ABCDEFG/[REDACTED] and /password/reset/"
        ) + &secret
            + "?email=a"
    );
    assert_eq!(report.count("shape:slack_webhook"), 1);
    let mut shapes = Shape::standard().unwrap();
    shapes.push(Shape::segment_after("reset", "/password/reset/").unwrap());
    let named = Redactor::builder().shapes(shapes).build().unwrap();
    let mut report = Report::default();
    assert_eq!(
        named.text_reported(&line, &mut report),
        joined(
            "posted to https://hooks.sl<>ack.com/services/T0ABCDEFG/B0ABCDEFG/[REDACTED] and /password/reset/[REDACTED]?email=a"
        )
    );
    assert_eq!(report.count("shape:reset"), 1);
    assert_eq!(
        cleaned(&named, json!({ "links": [line] })),
        json!({ "links": [named.text(&line)] })
    );
}

#[test]
fn what_is_under_a_key_goes_whole() {
    assert_eq!(
        cleaned(
            &standard(),
            json!({
                "headers": [{ "Authorization": ["one", "two"], "Accept": "text/html" }],
                "password": null,
                "token": { "nested": 1 },
                "count": 42,
                "done": true,
            })
        ),
        json!({
            "headers": [{ "Authorization": "[REDACTED]", "Accept": "text/html" }],
            "password": "[REDACTED]",
            "token": "[REDACTED]",
            "count": 42,
            "done": true,
        })
    );
}

#[test]
fn a_field_named_by_a_credential_is_renamed() {
    let redactor = Redactor::builder()
        .known(known(&["hunter2", "token"]))
        .build()
        .unwrap();
    assert_eq!(
        cleaned(
            &redactor,
            json!({ "by hunter2": { "a": "hunter2" }, "token": "x" })
        ),
        json!({ "by [REDACTED]": { "a": "[REDACTED]" }, "[REDACTED]": "[REDACTED]" })
    );
}

#[test]
fn fields_that_come_out_the_same_keep_no_value() {
    let redactor = Redactor::builder()
        .known(known(&["one1", "two2"]))
        .build()
        .unwrap();
    assert_eq!(
        cleaned(&redactor, json!({ "one1": 1, "two2": 2, "three": 3 })),
        json!({ "[REDACTED]": "[REDACTED]", "three": 3 })
    );
}

#[test]
fn a_key_that_a_marker_makes_is_a_key() {
    // Redacting twice would otherwise remove what redacting once left.
    let redactor = Redactor::builder()
        .known(known(&["hunter2"]))
        .marker("password")
        .build()
        .unwrap();
    assert_eq!(
        cleaned(&redactor, json!({ "hunter2": 1 })),
        json!({ "password": "password" })
    );
}

#[test]
fn a_report_names_the_rules_and_a_second_pass_reports_nothing() {
    let redactor = Redactor::builder()
        .known(vec![Secret::named("DB", "hunter2")])
        .build()
        .unwrap();
    let mut value = json!({ "api-key": "x", "said": ["hunter2", "db://u:p@h"] });
    let mut report = Report::default();
    redactor.value_reported(&mut value, &mut report).unwrap();
    assert_eq!(
        report.iter().collect::<Vec<_>>(),
        [("key:api_key", 1), ("known:DB", 1), ("shape:login", 1)]
    );

    let mut again = Report::default();
    redactor.value_reported(&mut value, &mut again).unwrap();
    assert!(again.is_empty());
    assert!(
        redactor
            .text_reported("now hunter2", &mut again)
            .ends_with("[REDACTED]")
    );
    assert_eq!(again.total(), 1);
}

#[test]
fn half_a_character_is_not_left_behind() {
    let redactor = Redactor::builder()
        .shapes(vec![Shape::new("byte", r"\xC3").unwrap()])
        .build()
        .unwrap();
    assert_eq!(
        redactor.text("\u{e9}\u{e9}n"),
        "[REDACTED]\u{fffd}[REDACTED]\u{fffd}n"
    );
}

#[test]
fn rules_that_cannot_be_kept_are_refused() {
    let refused = Redactor::builder().marker("**").build().unwrap_err();
    assert_eq!(refused.kind(), "marker");
}

#[test]
fn nothing_here_prints_a_known_value() {
    let builder = Redactor::builder().known(vec![Secret::named("DB", "hunter2")]);
    let redactor = builder.build().unwrap();
    let mut stream = redactor.stream();
    let _ = stream.push(b"on hunter2");
    for shown in [
        format!("{builder:?}"),
        format!("{redactor:?}"),
        format!("{stream:?}"),
    ] {
        assert!(shown.contains("DB"), "{shown}");
        assert!(!shown.contains("hunter2"), "{shown}");
        assert!(!shown.contains("104, 117, 110"), "{shown}");
    }
    assert!(format!("{stream:?}").contains("held: 10"), "{stream:?}");
}

/// If it were, each marker would uncover the key before it, and a line would be
/// read again for every key in it.
#[test]
fn a_marker_is_not_the_end_of_a_line() {
    for (text, expected) in [
        (
            "password: password: password: b \t",
            "password: password: password: [REDACTED] \t",
        ),
        (
            "Authorization: a Authorization: b c",
            "Authorization: a Authorization: [REDACTED]",
        ),
        ("password: the [REDACTED]", "password: the [REDACTED]"),
    ] {
        assert_eq!(standard().text(text), expected);
    }
}

/// A line is untrusted input, so no line may be read once for every place in it
/// where a rule could start. Bytes are counted and not seconds, which a busy
/// machine makes longer.
#[test]
fn twice_the_text_is_twice_the_work() {
    let keys = Redactor::builder().shapes(Vec::new()).build().unwrap();
    let work = |part: &str, length: usize| {
        let text = part.repeat(length.div_ceil(part.len()));
        looks(|| drop(keys.text(&text)))
    };
    for part in pairs() {
        let (once, twice) = (work(&part, 1_500), work(&part, 3_000));
        assert!(twice < once * 5 / 2, "{part:?} {once} {twice}");
        assert!(twice < 3_000 * 200, "{part:?} {twice}");
    }
    // A word with many keys in it is measured once.
    for part in [
        "password=a=b&",
        "password=\"a\"b",
        "password=`a`",
        "password=<<<a;",
    ] {
        let (once, twice) = (work(part, 3_000), work(part, 6_000));
        assert!(twice < once * 5 / 2, "{part:?} {once} {twice}");
    }
    // A flag may begin again and again within what an earlier one is given, and each byte
    // is looked at once at the least, or nothing was counted.
    for part in ["=(-u", "-u=(", "--user=(", "]-u,"] {
        let (once, twice) = (work(part, 3_000), work(part, 6_000));
        assert!(once >= 3_000, "{part:?} {once}");
        assert!(twice < once * 5 / 2, "{part:?} {once} {twice}");
    }
    // A run of one sign is passed in one look.
    for front in ["--token <<<", "--token <<<$(", "mysql -p", "password=$("] {
        let work = |length: usize| {
            let text = format!("{front}{}", "\\".repeat(length));
            looks(|| drop(keys.text(&text)))
        };
        let (once, twice) = (work(1_500), work(3_000));
        assert!(twice < once * 5 / 2, "{front:?} {once} {twice}");
    }
}

/// How a shell reads a word is not told where it is no plain one, so whatever it is
/// made of, the line goes. The texts are drawn from a seed, the same each time.
#[test]
fn a_secret_in_what_is_handed_over_never_shows_however_a_shell_reads_it() {
    const SECRET: &str = "zqxjkv";
    const HANDED: [&str; 10] = [
        "mysql -p",
        "sshpass -p ",
        "curl -u n:",
        "curl -un:",
        "tool --password ",
        "tool --token ",
        "tool --password-stdin <<<",
        "tool --password-stdin <<< ",
        "token=<<<",
        "PASSWORD=$(cat <<<",
    ];
    // None of them begins a plain word, whatever follows.
    const BEGUN: [&str; 18] = [
        "\"a\",b", "\"a\"]b", "'a'}b", "\"a\",$(", "a\"", "a'", "a\\", "$(", "$(echo ", "`",
        "$X\"", "${X\"", "\"\\", "'\\", "b\"", "$'", "\"\"a", "\"$(",
    ];
    // And what ends a word somewhere, or begins or ends a name, a list or a sentence.
    const PIECES: [&str; 41] = [
        "\"", "'", "\\", "$(", ")", "`", " ", "  ", "\t", "a", "b1", "$X", "<<<", "|", ";", ":",
        "=", ",", "]", "}", "[", "{", "(", "&", "<", ">", "#", "!", "-", "--", ".", "/", "?", "%",
        "@", "_", "n", // What may be an anchor, a tag or a key, and a note behind one.
        "&a:", "!x=", "&a=", ": # ",
    ];
    let redactor = standard();
    let mut state = 7_u32;
    let mut draw = |bound: usize| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        usize::try_from(state >> 8).unwrap() % bound
    };
    for _ in 0..4_000 {
        let mut text = format!("{}{}", HANDED[draw(10)], BEGUN[draw(18)]);
        let mut some = |text: &mut String| {
            for _ in 0..draw(6) {
                text.push_str(PIECES[draw(PIECES.len())]);
            }
        };
        some(&mut text);
        let mut rest = String::new();
        some(&mut rest);
        // A line that ends in one backslash goes on.
        if rest.len().is_multiple_of(3) {
            text.truncate(text.trim_end_matches('\\').len());
            text.push_str("\\\n");
            some(&mut text);
        }
        let text = format!("{text}{SECRET}{rest}\nafter");
        let shown = redactor.text(&text);
        assert!(!shown.contains(SECRET), "{text}\n{shown}");
        assert_eq!(redactor.text(&shown), shown, "{text}");
    }
}

/// The words a secret, `@`, is handed over in.
const WORDS: [&str; 12] = [
    "@",
    "\"@\"",
    "'@'",
    "\"@ b\"",
    "@\" b\"",
    "\"@\"b",
    "\"a\"@",
    "-@",
    "\"-@\"",
    "$(echo @)",
    "@\\ b",
    "`@`",
];

/// What is told of one word is no proof for the one after it, glued to it or not.
#[test]
fn each_secret_of_a_line_goes_that_goes_on_a_line_of_its_own() {
    const HANDED: [&str; 6] = [
        "password=<<<",
        "mysql -p",
        "sshpass -p ",
        "curl -u n:",
        "tool --password ",
        "tool --password-stdin <<<",
    ];
    let redactor = standard();
    for one in WORDS {
        for two in WORDS {
            for three in WORDS {
                let secrets = ["zqxjkv0", "zqxjkv1", "zqxjkv2"];
                let words = [one, two, three];
                let parts: Vec<String> = ["password=<<<", "token=<<<", "secret=<<<"]
                    .iter()
                    .zip(words)
                    .zip(secrets)
                    .map(|((handed, word), secret)| {
                        format!("{handed}{}", word.replace('@', secret))
                    })
                    .collect();
                let shown = redactor.text(&parts.join(";")).into_owned();
                assert!(!shown.contains("zqxjkv"), "{parts:?}\n{shown}");
            }
            for first in HANDED {
                for second in HANDED {
                    let one = format!("{first}{}", one.replace('@', "zqxjkv0"));
                    let two = format!("{second}{}", two.replace('@', "zqxjkv1"));
                    let left = [(&one, "zqxjkv0"), (&two, "zqxjkv1")]
                        .map(|(part, secret)| redactor.text(part).contains(secret));
                    for sign in [";", "&&", "|", "&", " ; "] {
                        let line = format!("{one}{sign}{two}");
                        let shown = redactor.text(&line);
                        for (left, secret) in left.iter().zip(["zqxjkv0", "zqxjkv1"]) {
                            assert!(*left || !shown.contains(secret), "{line}\n{shown}");
                        }
                    }
                }
            }
        }
    }
}

/// A flag's name ends where a command does, so what is glued to the flag is its own
/// whatever the next command is called.
#[test]
fn a_secret_is_read_as_one_whatever_the_command_that_is_glued_to_it_is_called() {
    let redactor = standard();
    for first in [
        "mysql -p@",
        "mysql -p-@",
        "curl -un:@",
        "curl -u n:@",
        "tool --password @",
        "mysql -p\"@\"",
    ] {
        for second in [
            "sshpass -p \"#\"",
            "dbpassword=#",
            "gh-token --token #",
            "mysql -p#",
            "passwd",
            "ls",
        ] {
            for sign in [";", "|", "||", "&", "&&", " ; "] {
                let line = format!("{first}{sign}{second}")
                    .replace('@', "zqxjkv0")
                    .replace('#', "zqxjkv1");
                let shown = redactor.text(&line);
                assert!(!shown.contains("zqxjkv"), "{line}\n{shown}");
            }
        }
    }
}

/// Before a flag that takes a credential, what looks like an anchor or a tag is the
/// value, and what is glued to a list is a word of its own.
#[test]
fn a_flag_is_read_behind_what_looks_like_an_anchor_and_glued_to_a_list() {
    let redactor = standard();
    for line in [
        r#""password": &curl -u n:@"#,
        r#""password": !tool --token @"#,
        r#""password": &sshpass -p @"#,
        r#""password": !!str --token @"#,
        r#""password": &curl -un:@"#,
        "password: [token=]--password @ --host -",
        "password: [token=]mysql -p@",
        "password: [token=]--password @x=--password -",
        r#""password": [1]--token @"#,
        r#""a": {"b": 1}--token @"#,
    ] {
        let shown = redactor.text(&line.replace('@', "zqxjkv")).into_owned();
        assert!(!shown.contains("zqxjkv"), "{line}\n{shown}");
    }
    // And one that no flag is behind is an anchor.
    assert_eq!(
        redactor.text("password: &base -s3cret"),
        "password: &base [REDACTED]"
    );
}

/// A word that begins as an anchor or a tag and ends as a key may be the value, or what
/// is before it.
#[test]
fn a_word_that_begins_as_an_anchor_and_ends_as_a_key_hides_what_is_after_it_and_goes() {
    const SIGNED: [&str; 9] = [
        "&a: ",
        "!x= ",
        "&a= ",
        "&a:",
        "!x=",
        "!a &b: ",
        "&token: ",
        "!token= ",
        "&password: ",
    ];
    let redactor = standard();
    let gone = |line: &str| {
        let shown = redactor.text(line).into_owned();
        assert!(!shown.contains("zqxjkv"), "{line}\n{shown}");
    };
    for key in [
        "password: ",
        "\"password\": ",
        "api_key: ",
        "- token: ",
        "DB_PASSWORD: ",
    ] {
        for signed in SIGNED {
            for end in ["", " # note", ": # note", "= # note"] {
                gone(&format!("{key}{signed}zqxjkv{end}"));
            }
        }
        for end in [": ", "= "] {
            for begin in ["", "&", "!"] {
                gone(&format!("{key}{begin}zqxjkv0{end}# zqxjkv1"));
            }
            gone(&format!("{key}&zqxjkv0{end}zqxjkv1"));
        }
        // Each of them may be the value of the one before.
        gone(&format!("{key}&token: --password zqxjkv"));
    }
    assert_eq!(
        redactor.text("password: &base: |"),
        "password: &[REDACTED] |"
    );
}

/// What is hidden may be what names the value after it.
#[test]
fn a_key_within_what_is_hidden_hides_the_value_after_it() {
    let redactor = standard();
    for line in [
        "--token <<EOTpassword: @",
        "--token <<EOTpassword= @",
        "--token <<EOT}token= @",
        "password = <<EOT\"token\": @",
        "token=<<<!password = @",
        "Authorization: &&Authorization: #@",
        "password=`a`)@",
        "\"password\": `a`&@",
        "--token password = @:|token=[",
        "token=<<<token={ '@",
        "password= ```@",
        "password = `a password: `;@",
        "password = Xyztoken=`@",
        "password: &token: @",
    ] {
        let shown = redactor.text(&line.replace('@', "zqxjkv")).into_owned();
        assert!(!shown.contains("zqxjkv"), "{line}\n{shown}");
    }
    // What begins a value and has nothing of it left gives the setting before it none.
    let shown = redactor.text("password= Hunter=`[REDACTED]").into_owned();
    assert!(!shown.contains("Hunter"), "{shown}");
}

/// A dash may begin what is given right after a flag of a letter, and in a string of
/// its own in a list, where it is no flag.
#[test]
fn a_secret_may_begin_with_a_dash() {
    for (text, expected) in [
        ("mysql -p-s3cret x", "mysql -p[REDACTED] x"),
        (
            r#"["--password", "-s3cret"], x"#,
            r#"["--password", "[REDACTED]"], x"#,
        ),
        (
            r#"["--password", "--host", "x"]"#,
            r#"["--password", "--host", "x"]"#,
        ),
        (
            r#"["--password", "-u", "x"]"#,
            r#"["--password", "-u", "x"]"#,
        ),
        ("mysql -p -h x", "mysql -p -h x"),
    ] {
        assert_eq!(standard().text(text), expected);
    }
}

/// `x` is found at the end of what is left each time, which would be a reading for
/// every one of them.
#[test]
fn a_text_is_read_a_few_times_at_most() {
    let redactor = Redactor::builder()
        .keys(Keys::none())
        .shapes(vec![Shape::new("end", "x$").unwrap()])
        .build()
        .unwrap();
    let few = "ok\nxxx [REDACTED] y";
    assert_eq!(redactor.text(few), "ok\nxxx [REDACTED] y");
    assert_eq!(
        redactor.text("ok\naxx\nok"),
        "ok\na[REDACTED][REDACTED]\nok"
    );
    let many = format!("ok\na{}\n[REDACTED] ok", "x".repeat(99));
    assert_eq!(redactor.text(&many), "ok\n[REDACTED]\n[REDACTED] ok");
}

/// The last reading that may remove a match one at a time is the eighth.
#[test]
fn what_is_left_after_the_last_reading_goes_as_a_line() {
    let redactor = Redactor::builder()
        .keys(Keys::none())
        .shapes(vec![Shape::new("end", "x$").unwrap()])
        .build()
        .unwrap();
    let eight = redactor.text("ok\naxxxxxxxx\nok");
    assert_eq!(eight, format!("ok\na{}\nok", "[REDACTED]".repeat(8)));
    assert_eq!(redactor.text("ok\naxxxxxxxxx\nok"), "ok\n[REDACTED]\nok");
}

/// A marker that is there already is text of its line: it is left, and what is
/// beside it and below it is still of the value. What ends the value is a
/// line no further in than the key, one that begins with a marker too.
#[test]
fn neither_a_marker_nor_a_blank_line_ends_a_block() {
    for (text, expected) in [
        (
            "client_secret: |\n  a [REDACTED] c\n  b",
            "client_secret: |\n  [REDACTED] [REDACTED] [REDACTED]\n  [REDACTED]",
        ),
        (
            "client_secret: |\n  [REDACTED]\n  a[REDACTED]\n  b\nnext: 1",
            "client_secret: |\n  [REDACTED]\n  [REDACTED][REDACTED]\n  [REDACTED]\nnext: 1",
        ),
        (
            "x: [REDACTED]\n client_secret: |\n  a\n [REDACTED] b\n  c",
            "x: [REDACTED]\n client_secret: |\n  [REDACTED]\n [REDACTED] b\n  c",
        ),
        (
            "client_secret: |\n  a\n   \n  b\nnext: 1",
            "client_secret: |\n  [REDACTED]\n   \n  [REDACTED]\nnext: 1",
        ),
    ] {
        assert_eq!(standard().text(text), expected);
        assert_eq!(standard().text(expected), expected, "redacted again");
    }
}

#[test]
fn a_builder_by_default_has_what_ships() {
    let text = "password: hunter2";
    let built = Builder::default().build().unwrap();
    assert_eq!(built.text(text), standard().text(text));
}

/// `inner` with `levels` lists around it, or as many objects of one field.
fn nested(levels: usize, in_objects: bool, inner: Value) -> Value {
    (0..levels).fold(inner, |value, _| {
        if in_objects {
            Value::Object(Map::from_iter([("a".to_owned(), value)]))
        } else {
            Value::Array(vec![value])
        }
    })
}

/// An object of `fields`, each moved into it: `json!` would write a value it
/// is handed by a call for each level.
fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(Map::from_iter(
        fields.map(|(name, value)| (name.to_owned(), value)),
    ))
}

/// How many lists and objects of one part are around what `value` holds
/// innermost, and that.
fn innermost(value: &Value) -> (usize, &Value) {
    let mut depth = 0;
    let mut value = value;
    loop {
        let inner = match value {
            Value::Array(items) => items.first(),
            Value::Object(fields) => fields.values().next(),
            _ => None,
        };
        match inner {
            Some(inner) => value = inner,
            None => return (depth, value),
        }
        depth = depth.saturating_add(1);
    }
}

fn reported(redactor: &Redactor, mut value: Value) -> (Value, Vec<(String, u64)>) {
    let mut report = Report::default();
    redactor.value_reported(&mut value, &mut report).unwrap();
    let fired = report
        .iter()
        .map(|(rule, count)| (rule.to_owned(), count))
        .collect();
    (value, fired)
}

#[test]
fn a_value_is_read_as_deep_as_the_bound_and_no_deeper() {
    assert_eq!(MOST_DEPTH, 256);
    for in_objects in [false, true] {
        let at = nested(MOST_DEPTH, in_objects, json!("db://u:p@h"));
        let (value, report) = reported(&standard(), at);
        assert_eq!(
            value,
            nested(MOST_DEPTH, in_objects, json!("db://[REDACTED]@h"))
        );
        assert_eq!(report, fired(&[("shape:login", 1)]));

        let past = nested(MOST_DEPTH + 1, in_objects, json!("db://u:p@h"));
        let (value, report) = reported(&standard(), past);
        assert_eq!(value, nested(MOST_DEPTH, in_objects, json!("[REDACTED]")));
        assert_eq!(
            report,
            fired(&[("overlong", 1)]),
            "what is in it is not read"
        );
        assert_eq!(reported(&standard(), value.clone()), (value, Vec::new()));
    }
}

#[test]
fn what_is_too_deep_goes_whole_whatever_it_holds() {
    let wide = json!([{ "password": "x" }, ["db://u:p@h"], 1]);
    let (value, report) = reported(&standard(), nested(MOST_DEPTH, false, wide));
    assert_eq!(value, nested(MOST_DEPTH, false, json!("[REDACTED]")));
    assert_eq!(report, fired(&[("overlong", 1)]));

    // A list of them is a marker for each.
    let several = json!([[], {}, "kept", null]);
    let (value, report) = reported(&standard(), nested(MOST_DEPTH - 1, true, several));
    assert_eq!(
        value,
        nested(
            MOST_DEPTH - 1,
            true,
            json!(["[REDACTED]", "[REDACTED]", "kept", null])
        )
    );
    assert_eq!(report, fired(&[("overlong", 2)]));

    let marker = Redactor::builder().marker("<gone>").build().unwrap();
    let (value, _) = reported(&marker, nested(MOST_DEPTH + 1, false, json!(1)));
    assert_eq!(value, nested(MOST_DEPTH, false, json!("<gone>")));
}

#[test]
fn what_is_deep_under_a_key_goes_by_the_key() {
    let deep = nested(MOST_DEPTH + 40, false, json!("x"));
    let (value, report) = reported(&standard(), json!({ "token": deep, "pass": [1] }));
    assert_eq!(
        value,
        json!({ "token": "[REDACTED]", "pass": "[REDACTED]" })
    );
    assert_eq!(report, fired(&[("key:pass", 1), ("key:token", 1)]));
}

#[test]
fn a_value_of_any_depth_is_read_without_a_call_for_each_level() {
    // Deeper than a stack holds a call for each level of, three times over:
    // read where it is, under a key, and under a name that is not answered.
    const DEEP: usize = 200_000;
    let redactor = Redactor::builder()
        .known(known(&["one1", "two2"]))
        .build()
        .unwrap();
    for in_objects in [false, true] {
        let deep = || nested(DEEP, in_objects, json!("x"));
        let (value, report) = reported(&redactor, deep());
        assert_eq!(innermost(&value), (MOST_DEPTH, &json!("[REDACTED]")));
        assert_eq!(report, fired(&[("overlong", 1)]));

        let (value, report) = reported(&redactor, object([("token", deep())]));
        assert_eq!(value, json!({ "token": "[REDACTED]" }));
        assert_eq!(report, fired(&[("key:token", 1)]));

        let (value, report) = reported(&redactor, object([("one1", deep()), ("two2", deep())]));
        assert_eq!(value, json!({ "[REDACTED]": "[REDACTED]" }));
        assert_eq!(report, fired(&[("known", 2), ("overlong", 2)]));
    }
}

#[test]
fn what_was_under_names_that_come_out_the_same_is_still_reported() {
    let redactor = Redactor::builder()
        .known(known(&["one1", "two2", "thr3", "hunter2"]))
        .build()
        .unwrap();
    let (value, report) = reported(
        &redactor,
        json!({
            "one1": ["hunter2", { "password": "x", "said": "db://u:p@h" }, 1, null, true],
            "two2": { "one1": "hunter2", "two2": [["hunter2"]], "token": "y" },
            "thr3": "hunter2",
            "other": "kept",
        }),
    );
    assert_eq!(
        value,
        json!({ "[REDACTED]": "[REDACTED]", "other": "kept" })
    );
    assert_eq!(
        report,
        fired(&[
            ("key:password", 1),
            ("key:token", 1),
            ("known", 9),
            ("shape:login", 1)
        ])
    );
}

#[test]
fn a_name_that_comes_out_as_a_key_is_counted_once_for_each_value() {
    let redactor = Redactor::builder()
        .known(known(&["one1", "two2", "thr3"]))
        .marker("password")
        .build()
        .unwrap();
    // The first is not under a key, the others are, and none is read twice.
    let (value, report) = reported(
        &redactor,
        json!({ "one1": "password", "thr3": ["two2"], "two2": { "a": "one1" } }),
    );
    assert_eq!(value, json!({ "password": "password" }));
    assert_eq!(report, fired(&[("key:password", 2), ("known", 3)]));
}

#[test]
fn a_list_or_an_object_under_a_key_never_means_otherwise() {
    let (value, report) = reported(
        &standard(),
        json!({ "pass": [12], "PWD": ["/home"], "tests_pass": { "a": 1 }, "pwd": "/home" }),
    );
    assert_eq!(
        value,
        json!({ "pass": "[REDACTED]", "PWD": "[REDACTED]", "tests_pass": "[REDACTED]", "pwd": "/home" })
    );
    assert_eq!(report.iter().map(|(_, count)| count).sum::<u64>(), 3);
}

#[test]
fn a_value_drops_a_part_at_a_time() {
    taken_apart(json!([1, "two", null, true, { "a": [{}] }]));
    taken_apart(nested(
        200_000,
        false,
        object([("a", nested(200_000, true, json!(1)))]),
    ));
}

/// A list of `items` numbers, which is one value more than it has items.
fn numbers(items: usize) -> Value {
    Value::Array(vec![Value::from(7); items])
}

#[test]
fn a_value_is_read_to_the_most_values_and_refused_one_past_them() {
    assert_eq!(MOST_VALUES, 1_000_000);
    let redactor = Redactor::builder().marker("<gone>").build().unwrap();

    let mut at = numbers(MOST_VALUES - 1);
    assert_eq!(redactor.value(&mut at), Ok(()));
    assert_eq!(at, numbers(MOST_VALUES - 1));

    let mut past = numbers(MOST_VALUES);
    let mut report = Report::default();
    assert_eq!(
        redactor.value_reported(&mut past, &mut report),
        Err(TooMany)
    );
    assert_eq!(past, json!("<gone>"), "nothing that was not read is left");
    assert!(report.is_empty());
}

#[test]
fn each_value_that_is_read_counts_wherever_it_is_held() {
    // A text, a list and an object each count one, as a number does.
    let three = || object([("a", json!(["x"]))]);
    let mut at = Value::Array(vec![three(); (MOST_VALUES - 1) / 3]);
    assert_eq!(standard().value(&mut at), Ok(()));
    assert_eq!(at, Value::Array(vec![three(); (MOST_VALUES - 1) / 3]));

    let mut past = Value::Array(vec![three(); (MOST_VALUES - 1) / 3 + 1]);
    assert_eq!(standard().value(&mut past), Err(TooMany));
    assert_eq!(past, json!("[REDACTED]"));
}

#[test]
fn what_is_not_read_does_not_count() {
    // Under a key, and deeper than is read: each is the marker, whatever
    // it held.
    let (value, report) = reported(
        &standard(),
        object([
            ("token", numbers(MOST_VALUES)),
            ("deep", nested(MOST_DEPTH - 1, false, numbers(MOST_VALUES))),
        ]),
    );
    assert_eq!(
        value,
        object([
            ("token", json!("[REDACTED]")),
            ("deep", nested(MOST_DEPTH - 1, false, json!("[REDACTED]"))),
        ])
    );
    assert_eq!(report, fired(&[("key:token", 1), ("overlong", 1)]));
}

#[test]
fn what_is_not_answered_counts_and_is_dropped_a_part_at_a_time() {
    let redactor = Redactor::builder()
        .known(known(&["one1", "two2"]))
        .build()
        .unwrap();
    // Both names come out the same, so both values are read for the report
    // alone. The second is read first and is too large, while the first,
    // deeper than a stack holds a call for each level of, is still unread.
    let mut value = object([
        ("one1", nested(200_000, false, json!(1))),
        ("two2", numbers(MOST_VALUES)),
    ]);
    let mut report = Report::default();
    assert_eq!(
        redactor.value_reported(&mut value, &mut report),
        Err(TooMany)
    );
    assert_eq!(value, json!("[REDACTED]"));
    assert_eq!(report.count("known"), 2);
}

#[test]
fn the_marker_a_refusal_leaves_is_read_as_any_text() {
    let redactor = standard();
    let mut value = numbers(MOST_VALUES);
    assert_eq!(redactor.value(&mut value), Err(TooMany));
    assert_eq!(redactor.value(&mut value), Ok(()));
    assert_eq!(value, json!("[REDACTED]"));
}

#[test]
fn what_is_taken_is_what_each_marker_stands_for() {
    let text =
        joined("GET /token/Zq3vR8kT2pW<>5nY7mB4x?token=s3cr3t&x=1 [REDACTED] password: hunter2");
    assert_eq!(
        taken(&standard(), &text),
        ["Zq3vR8kT2pW5nY7mB4x", "s3cr3t", "hunter2"]
    );
    assert_eq!(
        taken(&standard(), "an ordinary line [REDACTED]"),
        Vec::<String>::new()
    );
}

#[test]
fn what_a_later_reading_takes_with_a_marker_is_taken_whole() {
    let redactor = Redactor::builder()
        .keys(Keys::none())
        .shapes(vec![Shape::new("end", "x$").unwrap()])
        .build()
        .unwrap();
    assert_eq!(taken(&redactor, "ok\naxx\nok"), ["x", "x"]);
    assert_eq!(
        taken(&redactor, &format!("ok\na{}\nok", "x".repeat(9))),
        [format!("a{}", "x".repeat(9))]
    );
}

#[test]
fn a_known_value_that_overlaps_another_is_taken_with_it() {
    let redactor = Redactor::builder()
        .known(known(&["abcd", "cdef"]))
        .build()
        .unwrap();
    assert_eq!(taken(&redactor, "x abcdef y abcd"), ["abcdef", "abcd"]);
}
