use super::body::MOST_HELD_BYTES;
use super::marked::Showing;
use super::*;
use crate::Redactor;
use crate::block::MOST_RUN;
use crate::testing::{joined, known, pairs, taken};

fn rules(values: &[&str], shapes: Vec<Shape>) -> Rules {
    Rules::new(
        "[X]",
        &known(values),
        Showing::by_name(false),
        Keys::none(),
        shapes,
        None,
        None,
    )
    .unwrap()
}

/// What `rules` make of `text`, and what they report of it.
pub(super) fn redacted(rules: &Rules, text: &str) -> (String, Report) {
    let mut report = Report::default();
    let redacted = rules.redacted(text.as_bytes(), 0, &mut report).map_or_else(
        || text.to_owned(),
        |bytes| String::from_utf8(bytes).unwrap(),
    );
    (redacted, report)
}

fn shape(name: &str, pattern: &str) -> Shape {
    Shape::new(name, pattern).unwrap()
}

#[test]
fn a_marker_must_be_told_from_what_is_around_it() {
    for marker in ["", " ", "*", "ab", "***", "a\nb", "a\rb", "xyx", "abcab"] {
        assert_eq!(
            Rules::new(
                marker,
                &[],
                Showing::by_name(false),
                Keys::none(),
                Vec::new(),
                None,
                None
            )
            .unwrap_err(),
            RuleError::Marker {
                marker: marker.to_owned()
            }
        );
    }
    // Beside a marker that names a value, or one that is drawn from it, none
    // that another begins within; one that is a part of another is no other.
    let known = [Secret::named("DB", "hunter2")];
    let beside = |marker: &str, named: bool, key: Option<MarkerKey>| {
        let rules = Rules::new(
            marker,
            &known,
            Showing::by_name(named),
            Keys::none(),
            Vec::new(),
            None,
            key,
        );
        rules.map(drop).map_err(|error| error.kind())
    };
    let key = || Some(MarkerKey::new(Secret::new(vec![7; MarkerKey::SHORTEST])).unwrap());
    for marker in ["xy[", "x[RED", "x[REDACTED:DB]", "x[REDACTED:DB]y"] {
        assert_eq!(beside(marker, true, None), Err("marker"), "{marker}");
        assert_eq!(beside(marker, false, None), Ok(()), "{marker}");
    }
    for marker in ["x[RED", "x[REDACTED:~", "x[REDACTED:~1"] {
        assert_eq!(beside(marker, false, key()), Err("marker"), "{marker}");
        assert_eq!(beside(marker, false, None), Ok(()), "{marker}");
    }
    for marker in ["[REDACTED]", "[REDACTED:DB]", "DB]", "[RE", "x[REDACTED:A]"] {
        assert_eq!(beside(marker, true, None), Ok(()), "{marker}");
    }
    for marker in ["[REDACTED]", "(set, not shown)", "aab"] {
        assert_eq!(
            Rules::new(
                marker,
                &[],
                Showing::by_name(false),
                Keys::none(),
                Vec::new(),
                None,
                None
            )
            .unwrap()
            .marker(),
            marker
        );
    }
}

#[test]
fn values_that_overlap_become_one_marker_and_values_that_touch_two() {
    let rules = rules(&["abcd", "cdef", "gh"], Vec::new());
    assert_eq!(redacted(&rules, "-abcdef-").0, "-[X]-");
    assert_eq!(redacted(&rules, "-abcdefgh-").0, "-[X][X]-");
    assert_eq!(redacted(&rules, "-abcd-").0, "-[X]-");
}

#[test]
fn a_value_inside_a_longer_credential_does_not_hide_the_rest_of_it() {
    let rules = rules(&["mid"], vec![shape("long", "T[a-z]+")]);
    let (text, report) = redacted(&rules, "a Tabcmidxyz b mid");
    assert_eq!(text, "a [X] b [X]");
    assert_eq!(
        report.iter().collect::<Vec<_>>(),
        [("known", 1), ("shape:long", 1)]
    );
}

#[test]
fn one_marker_counts_for_the_rule_that_starts_first_and_then_the_first_rule() {
    let rules = rules(
        &["Tab"],
        vec![shape("one", "T[a-z]+"), shape("two", "T[a-z]+")],
    );
    let (_, report) = redacted(&rules, "Tabc Txyz");
    assert_eq!(
        report.iter().collect::<Vec<_>>(),
        [("known", 1), ("shape:one", 1)]
    );
}

#[test]
fn a_known_value_is_reported_by_its_name() {
    let rules = Rules::new(
        "[X]",
        &[Secret::named("SMTP", "abc")],
        Showing::by_name(false),
        Keys::none(),
        Vec::new(),
        None,
        None,
    )
    .unwrap();
    assert_eq!(redacted(&rules, "abc").1.count("known:SMTP"), 1);
    assert_eq!(
        format!("{rules:?}"),
        r#"Rules { marker: "[X]", rules: ["overlong", "", "known:SMTP"], spared: Spared { references: None, handed: 0, .. }, .. }"#
    );
}

#[test]
fn a_marker_is_a_wall() {
    let rules = rules(&["X", "a[", "]b"], vec![shape("run", "r.+")]);
    for text in ["[X]", "a[X]b", "[X][X]"] {
        let (same, report) = redacted(&rules, text);
        assert_eq!(same, text);
        assert!(report.is_empty());
    }
    assert_eq!(redacted(&rules, "r12[X]34 r5").0, "[X][X]34 [X]");
    assert_eq!(redacted(&rules, "[X] X a[ [X]").0, "[X] [X] [X] [X]");
}

#[test]
fn a_known_value_that_holds_a_marker_whole_goes_with_it() {
    let rules = rules(&["pa[X]ss", "[X]", "[X]x", "a[X", "y[X][X]"], Vec::new());
    let (text, report) = redacted(&rules, "pa[X]ss [X]x [X] a[X] y[X][X]");
    assert_eq!(text, "[X] [X] [X] a[X] [X]");
    assert_eq!(report.count("known"), 3);
    assert_eq!(report.total(), 3);
    // What it writes is a marker alone, which no reading finds a value in.
    assert_eq!(
        rules.redacted(text.as_bytes(), 0, &mut Report::default()),
        None
    );
    // Where it holds one from its first byte, its marker is drawn from all
    // of it.
    let key = MarkerKey::new(Secret::new(vec![7; MarkerKey::SHORTEST])).unwrap();
    let drawn = Rules::new(
        "[X]",
        &known(&["[X]ss"]),
        Showing::by_name(false),
        Keys::none(),
        Vec::new(),
        None,
        Some(key.clone()),
    )
    .unwrap();
    let (text, report) = redacted(&drawn, "[X]ss");
    assert_eq!(text, key.marker(b"[X]ss"));
    assert_eq!(report.count("known"), 1);
}

#[test]
fn a_shape_is_read_within_a_line() {
    let rules = rules(&[], vec![shape("any", "a[^b]*b")]);
    assert_eq!(redacted(&rules, "a1b\na2\nb\r\na3b").0, "[X]\na2\nb\r\n[X]");
    assert_eq!(redacted(&rules, "a\rb").0, "a\rb");
}

#[test]
fn what_a_marker_uncovers_is_removed_too() {
    // A line end where there was none: what the first pass removed made one.
    let rules = rules(&[], vec![shape("end", "[0-9]$")]);
    let (text, report) = redacted(&rules, "a123");
    assert_eq!(text, "a[X][X][X]");
    assert_eq!(report.count("shape:end"), 3);
}

#[test]
fn a_blank_value_is_not_looked_for() {
    let rules = rules(&["", " ", "\n"], Vec::new());
    assert_eq!(redacted(&rules, "a b\n").0, "a b\n");
    assert_eq!(rules.reach(), 0);
}

#[test]
fn the_reach_is_the_longest_value_that_can_lie_across_a_cut() {
    // Each byte escaped in six, the longest escape and the marker.
    assert_eq!(rules(&["abcd", "ab"], Vec::new()).reach(), 39);
    let shapes = || vec![shape("a", "a")];
    assert_eq!(rules(&["abcd", "ab"], shapes()).reach(), 0);
    assert_eq!(rules(&["abcdef", "a\nb"], shapes()).reach(), 6);
    // A value handed has a stream read by lines, as a shape has it.
    let handed = rules(&["abcd", "a\nb"], Vec::new());
    assert_eq!(handed.reach(), 39);
    let handed = handed.handing(&known(&["x"])).unwrap();
    assert_eq!(handed.reach(), 6);
    assert!(handed.by_line());
}

#[test]
fn what_is_settled_is_what_is_out_of_reach() {
    let text = "0123456789".repeat(4);
    assert_eq!(
        rules(&["abcd"], Vec::new()).settled(text.as_bytes(), 0, 0),
        1
    );
    assert_eq!(rules(&["abcd"], Vec::new()).settled(b"01", 0, 0), 0);
    let shapes = || vec![shape("a", "a")];
    assert_eq!(rules(&[], shapes()).settled(b"one\ntwo\nthree", 0, 8), 8);
    assert_eq!(rules(&[], shapes()).settled(b"one\ntwo\nthree", 3, 8), 8);
    assert_eq!(rules(&[], shapes()).settled(b"one\r", 0, 4), 4);
    assert_eq!(rules(&[], shapes()).settled(b"one", 0, 0), 0);
    assert_eq!(rules(&[], shapes()).settled(b"one", 3, 3), 0);
    // A last break within reach of the end is not yet settled: one before it is.
    assert_eq!(
        rules(&["a\nb"], shapes()).settled(b"one\ntwo\n12345", 0, 8),
        4
    );
}

#[test]
fn lines_are_where_they_were() {
    assert_eq!(
        lines(b"ab\n\r\ncd").collect::<Vec<_>>(),
        [0..2, 3..3, 4..4, 5..7]
    );
}

#[test]
fn an_end_with_no_beginning_runs_back_over_the_body_above_it() {
    let standard = rules(&[], Shape::standard().unwrap());
    let full = "QUJD".repeat(16);
    let end = joined("-----END PRIV<>ATE KEY-----");
    for (text, expected) in [
        (
            format!("x\n{full}\n{full}\nQUI=\n{end}';\ny"),
            "x\n[X]';\ny".to_owned(),
        ),
        (
            format!("{full}\r\n{full}\r\n{end}\r\ny"),
            "[X]\r\ny".to_owned(),
        ),
        (
            format!("1 w {full}\n1 w QUI=\n1 w {end}"),
            "1 w [X]".to_owned(),
        ),
        (format!("{full}\n{end}"), "[X]".to_owned()),
        (format!("{full}\nx {end}"), "[X]".to_owned()),
        // The lines of a key that began are its own; the one that is not may
        // be of another.
        (
            joined(&format!(
                "-----BEGIN PRIV<>ATE KEY-----\n{full}\n1 {full}\n1 {end}"
            )),
            "[X]1 [X]".to_owned(),
        ),
        // With a line between the one that cut it short and the end, the
        // first reading runs back over both, the cut line included: no
        // second reading is left to take it.
        (
            joined(&format!(
                "-----BEGIN PRIV<>ATE KEY-----\n{full}\n1 {full}\n1 {full}\n1 {end}"
            )),
            "[X]1 [X]".to_owned(),
        ),
        (
            joined(&format!("{full}\n-----BEGIN PRIV<>ATE KEY-----QUJD{end}")),
            format!("{full}\n[X]"),
        ),
        (format!("QUI=\n{full}\nQUI=\n{end}"), "QUI=\n[X]".to_owned()),
        // A short line above the nearest ends the run, whatever is above it.
        (
            format!("{full}\nQUI=\n{full}\n{end}"),
            format!("{full}\nQUI=\n[X]"),
        ),
        (format!("a b\n{full}\n{full}\n{end}"), "a b\n[X]".to_owned()),
        (
            format!("{}{end}", format!("{full}\n").repeat(MOST_RUN + 2)),
            format!("{full}\n{full}\n[X]"),
        ),
    ] {
        assert_eq!(redacted(&standard, &text).0, expected, "{text}");
    }
    for text in [format!("QUI=\n{end}"), format!("{full}\n\n{end}")] {
        assert_eq!(redacted(&standard, &text).0, text, "{text}");
    }
    let (_, report) = redacted(&standard, &format!("{full}\n{end}"));
    assert_eq!(report.total(), 1);
    let none = rules(&[], Vec::new());
    let text = format!("{full}\n{end}");
    assert_eq!(redacted(&none, &text).0, text);
}

#[test]
fn an_end_runs_back_over_a_line_of_a_body_however_long_it_is() {
    let standard = rules(&[], Shape::standard().unwrap());
    let full = "QUJD".repeat(16);
    let end = joined("-----END PRIV<>ATE KEY-----");
    for long in ["QUJD".repeat(129), "QUJD".repeat(1_000)] {
        let text = format!("{full}\n{long}\n{full}\n{end}");
        assert_eq!(redacted(&standard, &text).0, "[X]");
    }
}

#[test]
fn a_stream_holds_back_the_lines_of_a_body_an_end_could_run_back_over() {
    let standard = rules(&[], Shape::standard().unwrap());
    let full = "QUJD".repeat(16);
    let held = |text: &str| {
        let looked = &mut Looked::default();
        standard.held_back(text.as_bytes(), text.len(), None, looked, &mut Vec::new())
    };
    assert_eq!(held(&format!("a b\n{full}\n{full}\nQUI=\n")), 4);
    assert_eq!(held(&format!("a b\n{full}\n")), 4);
    assert_eq!(held("a b\nQUI=\n"), 9);
    assert_eq!(held(&format!("a b\nQUI=\n{full}\n")), 9);
    assert_eq!(held(&format!("a b\n{full}\nQUI=\n{full}\n")), 74);
    assert_eq!(held(&format!("1 w {full}\n")), 0);
    assert_eq!(
        held(&format!("{full}\n").repeat(MOST_RUN + 1)),
        full.len() + 1
    );
    // A long line of a body is held as a short one is, and so are the lines
    // an end in it runs back over.
    let long = "QUJD".repeat(129);
    assert_eq!(held(&format!("{full}\n{long}\n{full}\n")), 0);
    let ending = joined(&format!("-----END PRIV<>ATE KEY----- {long}"));
    assert_eq!(held(&format!("a b\n{full}\n{ending}\n")), 4);
    // No more bytes of them than MOST_HELD_BYTES are held, and of each line
    // above those, the word stands in for itself.
    let wide = format!("{}\n", "QUJD".repeat(500));
    let text = wide.repeat(40);
    let mut stand_in = Vec::new();
    let to = standard.held_back(
        text.as_bytes(),
        text.len(),
        None,
        &mut Looked::default(),
        &mut stand_in,
    );
    let lines = MOST_HELD_BYTES / wide.len();
    assert_eq!(to, (40 - lines) * wide.len());
    let words = (0..40 - lines).map(|line| line * wide.len()..line * wide.len() + 2000);
    assert_eq!(stand_in, words.collect::<Vec<_>>());
    assert_eq!(held(&wide.repeat(lines)), 0);
    // Exactly as many bytes are held, and a byte more is not.
    let even = format!("{}\n", &"QUJD".repeat(512)[1..]);
    let most = even.repeat(MOST_HELD_BYTES / even.len());
    assert_eq!(most.len(), MOST_HELD_BYTES);
    let stood_in = |text: &str| {
        let (looked, mut words) = (&mut Looked::default(), Vec::new());
        let to = standard.held_back(text.as_bytes(), text.len(), None, looked, &mut words);
        (to, words)
    };
    assert_eq!(stood_in(&most), (0, Vec::new()));
    assert_eq!(
        stood_in(&format!("Q{most}")),
        (even.len() + 1, std::iter::once(0..even.len()).collect())
    );
    // The end of a word may be of a body, once what is before it is taken,
    // and then nothing above it is. A quote written around what was taken is
    // of the word too.
    assert_eq!(held(&format!("a b\n-[X]{full}\n")), 4);
    assert_eq!(held(&format!("a b\n[X]-{full}\n")), 4);
    assert_eq!(held(&format!("a b\n[X]{full} -\n")), 74);
    assert_eq!(held(&format!("-{full}\n")), 0);
    assert_eq!(held(&format!("a b\n{full}\nx-{full}\n")), 69);
    assert_eq!(held(&format!("x-{}\n", &full[..39])), 0);
    assert_eq!(held(&format!("x-{}\n", &full[..38])), 41);
    assert_eq!(held(&format!("a {}\n", &full[..39])), 42);
    // An end that is held runs back over lines above it, as many as one end
    // does and the nearest of them short, and what is held is no more than
    // twice that.
    let end = joined("-----END PRIV<>ATE KEY-----");
    let ended = format!("{end}[X]{full}\n");
    assert_eq!(held(&format!("a b\n{full}\nQUI=\n{ended}")), 4);
    assert_eq!(held(&format!("a b\n{full}\n{end} next {full}\n")), 4);
    assert_eq!(held(&format!("a b\n{full}\n{end} QUI=\n{full}\n")), 100);
    let many = format!("{full}\n").repeat(MOST_RUN);
    assert_eq!(held(&format!("a b\n{many}{ended}")), 4);
    assert_eq!(held(&format!("a b\n{full}\n{many}{ended}")), 69);
    assert_eq!(held(&ended.repeat(2 * MOST_RUN + 1)), ended.len());
    // The lines after a key that begins in a line are its own, but not those
    // an end before it takes.
    let begin = joined("-----BEGIN PRIV<>ATE KEY-----");
    let keyed = format!("{begin}{full}\n");
    assert_eq!(held(&keyed), keyed.len());
    assert_eq!(held(&format!("{end}{keyed}")), 0);
}

#[test]
fn a_stream_holds_back_no_line_of_a_key_that_is_open() {
    let standard = rules(&[], Shape::standard().unwrap());
    let full = "QUJD".repeat(16);
    // The lines of a key that is open are its own, and the line that is not
    // one of them may be of another.
    let open = Carried {
        open: Some(Open(Some(0))),
        ..Carried::default()
    };
    let text = format!("{full}\n{full}\n1 {full}\n{full}\n");
    assert_eq!(
        standard.held_back(
            text.as_bytes(),
            text.len(),
            Some(&open),
            &mut Looked::default(),
            &mut Vec::new()
        ),
        130
    );
    // A key goes on past no marker, and where another begins in it, that one
    // goes on.
    let bare = joined("MIIEvQIB<>ADANBg") + &"QUJD".repeat(12);
    let unopened = format!("{bare}\n");
    assert_eq!(
        standard.held_back(
            unopened.as_bytes(),
            unopened.len(),
            None,
            &mut Looked::default(),
            &mut Vec::new()
        ),
        0
    );
    for (text, to) in [
        (format!("{full}\n{full}[X]{full}\n"), 65),
        (format!("[X]Version: 1{full}\n{full}\n"), 0),
        (format!("{bare}\",\n{full}\n"), bare.len() + 3),
        (format!("{bare}\n{full}\n"), bare.len() + 66),
    ] {
        let held = standard.held_back(
            text.as_bytes(),
            text.len(),
            Some(&open),
            &mut Looked::default(),
            &mut Vec::new(),
        );
        assert_eq!(held, to, "{text}");
    }
    let text = format!("{full}\n{full}\n");
    assert_eq!(
        standard.held_back(
            text.as_bytes(),
            130,
            Some(&open),
            &mut Looked::default(),
            &mut Vec::new()
        ),
        130
    );
    assert_eq!(
        standard.held_back(
            text.as_bytes(),
            130,
            Some(&Carried::default()),
            &mut Looked::default(),
            &mut Vec::new()
        ),
        0
    );
    let none = rules(&[], Vec::new());
    assert_eq!(
        none.held_back(
            format!("{full}\n").as_bytes(),
            65,
            None,
            &mut Looked::default(),
            &mut Vec::new()
        ),
        65
    );
}

/// Writing the marker in place of each range taken, in the text as it was
/// given, writes what the rules do, whatever is in the text.
#[test]
fn the_text_with_a_marker_for_each_range_taken_is_the_redacted_text() {
    let rules = Rules::new(
        "[X]",
        &known(&["hunter2", "[X]a"]),
        Showing::by_name(false),
        Keys::credentials(),
        Shape::standard().unwrap(),
        None,
        None,
    )
    .unwrap();
    for part in pairs() {
        let text = format!("{part} hunter2 [X]\n{part}");
        let mut written = String::new();
        let mut at = 0;
        for (range, _) in rules.taken(text.as_bytes()) {
            written.push_str(&text[at..range.start]);
            written.push_str("[X]");
            at = range.end;
        }
        written.push_str(&text[at..]);
        assert_eq!(written, redacted(&rules, &text).0, "{part:?}");
    }
}

#[test]
fn markers_that_share_text_are_one_and_those_that_touch_are_two() {
    let marker = |range: Range<usize>| Span::new(range, MARKER);
    assert_eq!(
        apart(vec![marker(6..9), marker(0..4), marker(2..5), marker(3..4)]),
        [marker(0..5), marker(6..9)]
    );
    assert_eq!(
        apart(vec![marker(4..8), marker(0..4)]),
        [marker(0..4), marker(4..8)]
    );
}

/// `text` redacted by `redactor`, checked to be redacted once however often
/// it is, and to be answered the same by a stream wherever it is cut.
fn answered(redactor: &Redactor, text: &str) -> String {
    let once = redactor.text(text).into_owned();
    assert_eq!(redactor.text(&once), once, "{text}");
    for cut in 0..=text.len() {
        let mut stream = redactor.stream();
        let mut out = stream.push(&text.as_bytes()[..cut]);
        out.extend(stream.push(&text.as_bytes()[cut..]));
        out.extend(stream.finish());
        assert_eq!(String::from_utf8(out).unwrap(), once, "{text} cut at {cut}");
    }
    once
}

#[test]
fn a_scalar_after_a_quoted_key_keeps_the_json_json() {
    let redactor = Redactor::builder()
        .keys(Keys::credentials().named(&["pin"]))
        .known(vec![Secret::named("PIN", "4321")])
        .named_known(true)
        .build()
        .unwrap();
    for (text, expected) in [
        (
            r#"{"pin": 1234, "x": 1}"#,
            r#"{"pin": "[REDACTED]", "x": 1}"#,
        ),
        (r#"{"pin":1234}"#, r#"{"pin":"[REDACTED]"}"#),
        (r#"{ "pin" :	-1.5e+3 }"#, r#"{ "pin" :	"[REDACTED]" }"#),
        (r#""pin": 0"#, r#""pin": "[REDACTED]""#),
        (r#"{\"pin\":12}"#, r#"{\"pin\":\"[REDACTED]\"}"#),
        ("{'pin': 12}", "{'pin': '[REDACTED]'}"),
        (r#"{"pin": 4321}"#, r#"{"pin": "[REDACTED:PIN]"}"#),
        (r#"{"pin": 012}"#, r#"{"pin": [REDACTED]}"#),
        ("[pin] => 12", "[pin] => [REDACTED]"),
        (
            r#"{"id_token": true, "password": null}"#,
            r#"{"id_token": true, "password": null}"#,
        ),
        (r#"{"password": false}"#, r#"{"password": false}"#),
        (r#"{"password": "1234"}"#, r#"{"password": "[REDACTED]"}"#),
        ("password: 1234", "password: [REDACTED]"),
        ("password=1234", "password=[REDACTED]"),
    ] {
        assert_eq!(answered(&redactor, text), expected, "{text}");
    }
    for (value, text, expected) in [
        (":1234", r#"{"pin":1234}"#, r#"{"pin"[REDACTED]}"#),
        ("1234}", r#"{"pin":1234}"#, r#"{"pin":[REDACTED]"#),
        (
            "x",
            r#"{"pin":1,"pin":22}"#,
            r#"{"pin":"[REDACTED]","pin":"[REDACTED]"}"#,
        ),
    ] {
        let redactor = Redactor::builder()
            .keys(Keys::none().named(&["pin"]))
            .known(known(&[value]))
            .build()
            .unwrap();
        assert_eq!(answered(&redactor, text), expected, "{text}");
    }
    // Read again, the marker within its quotes is a wall that cuts it.
    let again = Redactor::builder()
        .keys(Keys::none().named(&["pin"]))
        .shapes(vec![Shape::new("end", "x$").unwrap()])
        .build()
        .unwrap();
    assert_eq!(
        again.text(r#"{"pin":12} axx"#),
        r#"{"pin":"[REDACTED]"} a[REDACTED][REDACTED]"#
    );
    assert_eq!(taken(&again, r#"{"pin":12} axx"#), ["12", "x", "x"]);
    assert_eq!(
        taken(&redactor, r#"{"pin": 1234, "token": "abc"}"#),
        ["1234", "abc"]
    );
}
