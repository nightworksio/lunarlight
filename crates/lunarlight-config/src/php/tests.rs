use super::*;
use crate::Kind;

mod runs;

fn read(text: &str) -> Php {
    Php::read(text, Limits::new()).unwrap()
}

fn text(said: &str) -> Value {
    Value::Text(said.to_owned())
}

const NONE: &[&str] = &[];

const CONFIG: &str = "<?php\n\nuse App\\Support\\Str;\n\nreturn [\n\n    /*\n    |----\n    | Name\n    |----\n    */\n\n    'name' => env('APP_NAME', 'Shop'),\n\n    'env'      => 'production',\n    'debug'    => (bool) env('APP_DEBUG', false),\n    'url'      => \"http://localhost\",\n\n    'providers' => [\n        App\\Providers\\AppServiceProvider::class,\n    ],\n\n    // The locale.\n    'locale' => 'en',\n\n];\n";

#[test]
fn a_file_of_settings_is_edited_as_its_author_writes_it() {
    let mut file = read(CONFIG);
    assert_eq!(file.get(&["env"]), Some(text("production")));
    assert_eq!(file.get(&["name"]), Some(Value::Expression));
    assert_eq!(
        file.get(&["providers"]),
        Some(Value::Array(vec![(
            Some("0".to_owned()),
            Value::Expression
        )]))
    );
    file.set(&["env"], &text("local")).unwrap();
    file.insert_at(NONE, 2, "timezone", &text("UTC")).unwrap();
    file.insert(NONE, "cipher", &text("AES-256-CBC")).unwrap();
    file.put(&["mail", "from", "address"], &text("a@b"))
        .unwrap();
    file.remove(&["locale"]).unwrap();
    file.rename(&["url"], "app_url").unwrap();
    file.insert(&["providers"], "1", &text("x")).unwrap();
    assert_eq!(
        file.text(),
        CONFIG
            .replace("'production',", "'local',\n    'timezone' => 'UTC',")
            .replace("'url'      ", "'app_url'  ")
            .replace("::class,\n", "::class,\n        'x',\n")
            .replace(
                "\n    // The locale.\n    'locale' => 'en',\n",
                "\n    'cipher' => 'AES-256-CBC',\n    'mail' => [\n        'from' => [\n            'address' => 'a@b',\n        ],\n    ],\n"
            )
    );
    assert_eq!(file.original(), CONFIG);
}

#[test]
fn nothing_says_what_the_file_holds() {
    let file = read("<?php return ['secret' => 'hunter2', 'list' => [], 'call' => f()];");
    assert_eq!(format!("{file:?}"), "Php { elements: 3, .. }");
    let held = format!("{:?}", file.get(NONE));
    assert_eq!(held, "Some(Array)");
    let shown: Vec<String> = ["secret", "list", "call"]
        .iter()
        .map(|key| format!("{:?}", file.get(&[key]).unwrap()))
        .collect();
    assert_eq!(shown, ["Text", "Array", "Expression"]);
}

#[test]
fn each_reason_has_a_name_and_says_what_is_wrong() {
    let reasons = [
        Reason::Refused,
        Reason::TooDeep,
        Reason::NoArray,
        Reason::Expression,
    ];
    let said: Vec<(&str, String)> = reasons
        .iter()
        .map(|reason| (Kind::Php(*reason).name(), Kind::Php(*reason).to_string()))
        .collect();
    assert_eq!(
        said,
        [
            ("php", "the file is not PHP as it is read here".to_owned()),
            ("php_too_deep", "arrays are nested too deep".to_owned()),
            (
                "php_no_array",
                "the file returns no array written in it".to_owned()
            ),
            (
                "php_expression",
                "an expression is kept, and never written".to_owned()
            ),
        ]
    );
    let ids = reasons.map(|reason| lunarlight_said::Says::said(&reason).id().to_owned());
    assert_eq!(
        ids,
        ["refused", "too_deep", "no_array", "expression"].map(|id| format!("config.php.{id}"))
    );
}

#[test]
fn a_file_is_read_within_its_lines() {
    let error = Php::read("<?php\nreturn [];\n", Limits::new().lines(1)).unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyLines { limit: 1 });
}

#[test]
fn a_file_an_edit_makes_too_large_is_refused_about_the_path() {
    let mut file = Php::read("<?php return ['a' => 'b'];", Limits::new().bytes(30)).unwrap();
    let error = file.set(&["a"], &text("a long text")).unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge { limit: 30 });
    assert_eq!(error.path(), Some(&["a".to_owned()][..]));
    assert_eq!(file.text(), "<?php return ['a' => 'b'];");
}

#[test]
fn a_refusal_of_the_file_s_own_array_names_no_path_and_one_of_a_key_its_path() {
    let mut file = read("<?php return ['a' => 'b'];");
    let own = file
        .set::<&str>(&[], &Value::Array(Vec::new()))
        .unwrap_err();
    assert_eq!(
        (own.reason(), own.at(), own.path()),
        (Kind::NoPath, Some(13), None)
    );
    let key = file.set(&["x"], &text("y")).unwrap_err();
    assert_eq!(
        (key.reason(), key.at(), key.path()),
        (Kind::NoPath, Some(13), Some(&["x".to_owned()][..]))
    );
}

#[test]
fn an_expression_in_an_array_is_refused_and_nothing_is_written() {
    let mut file = read("<?php return ['a' => 'b'];");
    let value = Value::Array(vec![(Some("x".to_owned()), Value::Expression)]);
    let error = file.put(&["c"], &value).unwrap_err();
    assert_eq!(error.reason(), Kind::Php(Reason::Expression));
    assert_eq!(
        (error.at(), error.path()),
        (None, Some(&["c".to_owned()][..]))
    );
}

#[test]
fn a_value_is_written_only_until_it_passes_the_writer_s_bytes() {
    let file = "<?php return [\n    'a' => 'b',\n];";
    let root = read::read(file).unwrap();
    let style = layout::Layout::new(file).style(&root);
    let place = write::Place {
        indent: String::new(),
        lined: true,
        long: false,
        aligned: false,
    };
    let value = Value::Array(vec![
        (Some("x".to_owned()), text("1")),
        (Some("y".to_owned()), text("2")),
    ]);
    let written = |most| {
        let writer = write::Writer {
            style: &style,
            most,
        };
        writer.value(&value, &place)
    };
    // An element is written while what is written is no longer than
    // `most`, as long as it included.
    assert_eq!(written(1).as_deref(), Some("[\n"));
    assert_eq!(written(2).as_deref(), Some("[\n    'x' => '1',\n"));
    assert_eq!(
        written(18).as_deref(),
        Some("[\n    'x' => '1',\n    'y' => '2',\n]")
    );
}

#[test]
fn arrays_written_under_a_wide_indentation_stop_at_the_bytes() {
    // The file indents by half its bytes, so each array written within it
    // is indented as wide as the file, and wider: what is written stops
    // once it passes the bytes, and is refused for them.
    let start = format!(
        "<?php\n\nreturn [\n{}'a' => 'b',\n];\n",
        " ".repeat(500_000)
    );
    let mut file = read(&start);
    let limit = Limits::new().most_bytes();
    let error = file.set(&["a"], &nested(60, text("v"))).unwrap_err();
    assert_eq!(
        (error.reason(), error.at(), error.path()),
        (
            Kind::TooLarge { limit },
            Some(limit),
            Some(&["a".to_owned()][..])
        )
    );
    // An expression past where it would stop is refused all the same.
    let value = Value::Array(vec![
        (Some("k".to_owned()), nested(60, text("v"))),
        (Some("x".to_owned()), Value::Expression),
    ]);
    let error = file.set(&["a"], &value).unwrap_err();
    assert_eq!(error.reason(), Kind::Php(Reason::Expression));
    assert_eq!(file.text(), start);
}

/// `inner` within `levels` arrays, each its one element under the key `k`.
fn nested(levels: usize, inner: Value) -> Value {
    (0..levels).fold(inner, |inner, _| {
        Value::Array(vec![(Some("k".to_owned()), inner)])
    })
}

/// Takes `value` apart a level at a time, so that a test's value deeper
/// than its stack goes without recursion.
fn dismantle(mut value: Value) {
    while let Value::Array(mut entries) = value {
        value = entries.pop().map_or(Value::Expression, |(_, inner)| inner);
    }
}

#[test]
fn a_path_far_past_the_depth_is_refused_before_anything_is_written() {
    let mut file = read("<?php return ['a' => 'b'];");
    let path = vec!["k"; 100_000];
    let error = file.put(&path, &text("v")).unwrap_err();
    assert_eq!(error.reason(), Kind::Php(Reason::TooDeep));
    assert_eq!(
        (error.at(), error.path().map(<[String]>::len)),
        (None, Some(100_000))
    );
    assert_eq!(file.text(), "<?php return ['a' => 'b'];");
}

#[test]
fn a_value_far_past_the_depth_is_refused_before_anything_is_written() {
    let mut file = read("<?php return ['a' => 'b'];");
    let value = nested(100_000, text("v"));
    let refusals = [
        file.set(&["a"], &value).unwrap_err(),
        file.put(&["c"], &value).unwrap_err(),
        file.insert(NONE, "c", &value).unwrap_err(),
        file.insert_at(NONE, 0, "c", &value).unwrap_err(),
    ];
    dismantle(value);
    let seen: Vec<_> = refusals
        .iter()
        .map(|error| {
            (
                error.reason(),
                error.at(),
                error.path().map(<[String]>::len),
            )
        })
        .collect();
    let deep = (Kind::Php(Reason::TooDeep), None, Some(1));
    assert_eq!(seen, [deep; 4]);
    assert_eq!(file.text(), "<?php return ['a' => 'b'];");
}

#[test]
fn the_path_and_the_value_are_counted_together_against_the_depth() {
    let start = "<?php return [];";
    // The file's own array is one deep, so a text at a path of the depth
    // is in the deepest array a file may have.
    let mut file = read(start);
    let deepest = vec!["k"; MOST_DEPTH];
    file.put(&deepest, &text("v")).unwrap();
    assert_eq!(file.get(&deepest), Some(text("v")));
    let mut file = read(start);
    let error = file.put(&vec!["k"; MOST_DEPTH + 1], &text("v"));
    assert_eq!(error.unwrap_err().reason(), Kind::Php(Reason::TooDeep));
    // A key inserted is a step of the path, and an empty array is as deep
    // as any other.
    let mut file = read(start);
    let value = nested(MOST_DEPTH - 2, Value::Array(Vec::new()));
    file.insert(NONE, "k", &value).unwrap();
    let mut file = read(start);
    let error = file.insert(NONE, "k", &nested(1, value)).unwrap_err();
    assert_eq!(
        (error.reason(), error.path()),
        (Kind::Php(Reason::TooDeep), Some(&["k".to_owned()][..]))
    );
    // The file's own array names no setting.
    let error = read(start)
        .set::<&str>(&[], &nested(MOST_DEPTH + 1, text("v")))
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.path()),
        (Kind::Php(Reason::TooDeep), None)
    );
}

#[test]
fn a_value_is_within_the_depth_where_its_arrays_are_no_deeper_than_a_file_s() {
    let deepest = nested(MOST_DEPTH - 1, Value::Array(Vec::new()));
    assert_eq!(deepest.within_depth(), Ok(()));
    // The file's own array is set to no value, but not for its depth.
    let error = read("<?php return [];").set(NONE, &deepest);
    assert_eq!(error.unwrap_err().reason(), Kind::NoPath);
    // One past, it is refused as an edit of the file's own array refuses
    // it, about no setting.
    let past = nested(1, deepest);
    let error = past.within_depth().unwrap_err();
    assert_eq!(
        (error.reason(), error.at(), error.path()),
        (Kind::Php(Reason::TooDeep), None, None)
    );
    assert_eq!(read("<?php return [];").set(NONE, &past), Err(error));
    // A text or an expression holds no array.
    assert_eq!(text("v").within_depth(), Ok(()));
    assert_eq!(Value::Expression.within_depth(), Ok(()));
    let far = nested(100_000, text("v"));
    let refused = far.within_depth().map_err(|error| error.reason());
    dismantle(far);
    assert_eq!(refused, Err(Kind::Php(Reason::TooDeep)));
}

#[test]
fn an_element_with_no_key_is_written_with_none() {
    let mut file = read("<?php return [];");
    let value = Value::Array(vec![(None, text("x")), (Some("k".to_owned()), text("y"))]);
    file.insert(NONE, "a", &value).unwrap();
    assert_eq!(file.text(), "<?php return ['a' => ['x', 'k' => 'y']];");
    assert_eq!(
        file.get(&["a"]),
        Some(Value::Array(vec![
            (Some("0".to_owned()), text("x")),
            (Some("k".to_owned()), text("y")),
        ]))
    );
}

#[test]
fn an_edit_in_a_key_written_twice_is_of_the_last() {
    let mut file = read("<?php return ['a' => 'x', 'b' => 'y', 'a' => 'z'];");
    file.set(&["a"], &text("w")).unwrap();
    assert_eq!(
        file.text(),
        "<?php return ['a' => 'x', 'b' => 'y', 'a' => 'w'];"
    );
    file.rename(&["a"], "c").unwrap();
    assert_eq!(
        file.text(),
        "<?php return ['a' => 'x', 'b' => 'y', 'c' => 'w'];"
    );
    assert_eq!(file.get(&["a"]), Some(text("x")));
}

#[test]
fn a_spread_is_stepped_past_and_named_by_nothing() {
    let mut file = read("<?php return [...$more, 'a' => 'b'];");
    file.set(&["a"], &text("c")).unwrap();
    file.remove(&["a"]).unwrap();
    assert_eq!(file.text(), "<?php return [...$more];");
    let error = file.rename(&["0"], "x").unwrap_err();
    assert_eq!(error.reason(), Kind::NoPath);
}

/// The indent the file `text` writes an element on a line of its own by.
fn unit(text: &str) -> String {
    let root = read::read(text).unwrap();
    layout::Layout::new(text).style(&root).unit
}

#[test]
fn the_indent_is_of_the_first_element_on_a_line_of_its_own() {
    assert_eq!(unit("<?php return [\n  1,\n      2,\n];"), "  ");
    assert_eq!(
        unit("<?php return [\n\n  1,\n];"),
        "  ",
        "a blank line before it"
    );
    assert_eq!(
        unit("<?php return [\n  /* a */ 1,\n];"),
        "  ",
        "a comment before it"
    );
    assert_eq!(
        unit("<?php return [1,\n  2];"),
        "    ",
        "the array's elements are not on lines of their own"
    );
    assert_eq!(
        unit("<?php return [\n1\n  , 2,\n];"),
        "    ",
        "a comma heads the line, not the element"
    );
    assert_eq!(
        unit("<?php return [1,\n    'a' => [\n        'b',\n    ]];"),
        "    ",
        "past the indent of the array's own line"
    );
}

#[test]
fn an_edit_of_many_elements_on_one_line_reads_the_line_once() {
    // Each element on a line shared by many, under a long indent: read back
    // over for each element, this is some 10^11 bytes of work.
    let text = format!(
        "<?php return [\n{}{}];",
        " ".repeat(400_000),
        "1,".repeat(300_000)
    );
    let mut file = read(&text);
    file.set(&["0"], &self::text("x")).unwrap();
    assert_eq!(
        file.text(),
        text.replacen(
            &format!("{}1,", " ".repeat(400_000)),
            &format!("{}'x',", " ".repeat(400_000)),
            1
        )
    );
}
