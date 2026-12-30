use lunarlight_secret::REDACTED;
use lunarlight_testkit::FakeScrub;

use super::*;

/// The namespace of the tests' program.
const SHOP: &str = "shop";

/// The fields a line of the tests' program keeps of `fields`, each its name
/// and its value, through a redactor of the rules that ship.
fn kept(fields: &[LogField]) -> Vec<(String, Value)> {
    let scrub = FakeScrub::shipped();
    let mut kept = Kept::new(SHOP);
    for field in fields {
        kept.keep(&scrub, field);
    }
    let fields = kept.fields();
    fields
        .into_iter()
        .map(|field| (field.name.into_owned(), field.value))
        .collect()
}

/// `name` and `value`, as [`kept`] answers a field.
fn pair(name: &str, value: impl Into<Value>) -> (String, Value) {
    (name.to_owned(), value.into())
}

/// Words of [`MOST_LOG_TEXT`] bytes, the last a space.
fn words() -> String {
    "a b ".repeat(MOST_LOG_TEXT / 4)
}

/// A list of `texts`.
fn list(texts: &[&str]) -> Value {
    let texts: Vec<String> = texts.iter().map(|text| (*text).to_owned()).collect();
    Value::from(texts)
}

#[test]
fn a_name_is_written_as_a_convention_writes_one() {
    let longest = format!("a{}", "b".repeat(127));
    for name in [
        "a",
        "order.id",
        "http.response.status_code",
        "a1.b2",
        &longest,
    ] {
        assert!(named(name), "{name}");
    }
    let longer = format!("a{}", "b".repeat(128));
    for name in [
        "", "1a", ".a", "_a", "a.", "a_", "a..b", "a__b", "a._b", "a_.b", "Order", "order id",
        "order-id", "a\nb", "é", &longer,
    ] {
        assert!(!named(name), "{name:?}");
    }
}

#[test]
fn a_namespace_that_is_no_handed_field_s_is_known_by_its_whole_name() {
    let kept = Kept::new(SHOP);
    for name in ["otel", "otel.scope.name", "shop", "shop.order.id"] {
        assert!(kept.reserved(name), "{name}");
    }
    for name in ["shopping.id", "order.shop", "otel_id", "order"] {
        assert!(!kept.reserved(name), "{name}");
    }
}

#[test]
fn a_field_is_kept_under_its_name_and_a_name_that_is_none_is_named_once() {
    let fields = kept(&[
        field("order.id", 7),
        field("Order", 1),
        field("otel.scope.name", 1),
        field("shop.log.cut", 1),
        field("Order", 2),
        field("order.id", 8),
    ]);
    assert_eq!(
        fields,
        [
            pair("order.id", 8),
            pair(
                "shop.log.refused",
                list(&["Order", "otel.scope.name", "shop.log.cut"])
            ),
        ]
    );
}

#[test]
fn a_field_of_the_program_s_own_may_be_named_in_its_namespace() {
    let scrub = FakeScrub::shipped();
    let mut kept = Kept::new(SHOP);
    kept.keep_own(&scrub, &field("shop.run.id", "r-1"));
    let fields = kept.fields();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields.first().map(LogField::name), Some("shop.run.id"));
}

#[test]
fn a_field_passes_the_redactor_by_its_name_and_by_its_value() {
    let fields = kept(&[
        field("api_key", "k-7f3a"),
        field(
            "note.tags",
            vec!["a".to_owned(), "password=swordfish".to_owned()],
        ),
        field("note.text", "signed in with password=swordfish"),
    ]);
    assert_eq!(
        fields,
        [
            pair("api_key", REDACTED),
            pair("note.tags", list(&["a", &format!("password={REDACTED}")])),
            pair("note.text", format!("signed in with password={REDACTED}")),
        ]
    );
}

#[test]
fn a_field_that_is_too_long_is_cut_and_named_and_one_that_fits_is_not() {
    let whole = words();
    let longer = format!("{whole}b");
    let fields = kept(&[
        field("note.whole", whole.as_str()),
        field("note.long", longer.as_str()),
        field("note.sizes", vec![1_i64; 513]),
        // One written again in place of one that was cut is judged anew.
        field("note.again", longer.as_str()),
        field("note.again", "short"),
    ]);
    assert_eq!(
        fields,
        [
            pair("note.whole", whole.as_str()),
            pair("note.long", whole.as_str()),
            pair("note.sizes", vec![1_i64; 512]),
            pair("note.again", "short"),
            pair("shop.log.cut", list(&["note.long", "note.sizes"])),
        ]
    );
}

#[test]
fn fields_past_the_most_are_left_out_and_counted_and_a_name_held_is_still_set() {
    let names: Vec<&'static str> = (0..=65)
        .map(|place| &*Box::leak(format!("f{place}").into_boxed_str()))
        .collect();
    let mut told: Vec<LogField> = names.iter().map(|&name| field(name, 1)).collect();
    told.push(field("f0", 2));
    let fields = kept(&told);
    assert_eq!(fields.len(), 65);
    assert_eq!(fields.first(), Some(&pair("f0", 2)));
    assert_eq!(fields.get(63), Some(&pair("f63", 1)));
    assert_eq!(fields.last(), Some(&pair("shop.log.dropped", 2_i64)));
}

#[test]
fn as_many_names_that_are_none_are_named_as_a_line_keeps_fields() {
    let names: Vec<&'static str> = (0..=64)
        .map(|place| &*Box::leak(format!("F{place}").into_boxed_str()))
        .collect();
    let told: Vec<LogField> = names.iter().map(|&name| field(name, 1)).collect();
    let most = names.get(..64).unwrap();
    assert_eq!(kept(&told), [pair("shop.log.refused", list(most))]);
}

#[test]
fn a_line_s_text_is_cut_and_named_where_it_is_too_long() {
    let scrub = FakeScrub::shipped();
    let mut told = Kept::new(SHOP);
    let whole = words();
    assert_eq!(told.text(&scrub, &whole), whole);
    assert_eq!(told.cut, [] as [String; 0]);
    // The last character does not fit whole, and is left out.
    let text = format!("{}é", whole.trim_end());
    let cut = told.text(&scrub, &text);
    assert_eq!(cut.len(), MOST_LOG_TEXT.saturating_sub(1));
    assert_eq!(told.cut, ["shop.log.message"]);
}

#[test]
fn an_exception_is_its_words_and_those_of_each_error_it_came_of() {
    #[derive(Debug)]
    struct Unpaid(std::io::Error);

    impl fmt::Display for Unpaid {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("the order was not paid")
        }
    }

    impl Error for Unpaid {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(&self.0)
        }
    }

    let told = exception(&Unpaid(std::io::Error::other("the bank is closed")));
    assert_eq!(told.name(), "exception.message");
    assert_eq!(
        told.value(),
        &Value::from("the order was not paid: the bank is closed")
    );
}

#[test]
fn an_exception_that_came_of_itself_is_read_no_more_than_a_bound() {
    #[derive(Debug)]
    struct Circular;

    impl fmt::Display for Circular {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a")
        }
    }

    impl Error for Circular {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(self)
        }
    }

    let told = exception(&Circular);
    assert_eq!(told.value(), &Value::from(["a"; 16].join(": ")));
}

#[test]
fn a_field_shows_its_name_and_its_value_s_kind() {
    assert_eq!(format!("{:?}", field("a", "hunter2")), "a: Text");
    assert!(!field("a", 1).is_said());
    assert!(field("a", 1).said().is_said());
    assert_eq!(field("a", 1).said().value(), &Value::from(1));
}
