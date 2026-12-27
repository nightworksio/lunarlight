use super::*;

#[test]
fn each_type_is_bound_as_its_value() {
    assert_eq!(Value::Null.value(), Value::Null);
    assert_eq!(7_i64.value(), Value::Integer(7));
    assert_eq!((-8_i8).value(), Value::Integer(-8));
    assert_eq!((-16_i16).value(), Value::Integer(-16));
    assert_eq!((-32_i32).value(), Value::Integer(-32));
    assert_eq!(8_u8.value(), Value::Integer(8));
    assert_eq!(16_u16.value(), Value::Integer(16));
    assert_eq!(u32::MAX.value(), Value::Integer(4_294_967_295));
    assert_eq!(true.value(), Value::Integer(1));
    assert_eq!(false.value(), Value::Integer(0));
    assert_eq!("a".value(), Value::Text("a".to_owned()));
    assert_eq!(String::from("b").value(), Value::Text("b".to_owned()));
    assert_eq!((&String::from("c")).value(), Value::Text("c".to_owned()));
    assert_eq!(vec![1_u8].value(), Value::Bytes(vec![1]));
    assert_eq!([2_u8].as_slice().value(), Value::Bytes(vec![2]));
    assert_eq!(Some(3_i64).value(), Value::Integer(3));
    assert_eq!(None::<i64>.value(), Value::Null);
}

#[test]
fn a_tuple_binds_its_values_in_order() {
    assert_eq!(().values(), Vec::<Value>::new());
    assert_eq!(vec![Value::Null].values(), [Value::Null]);
    assert_eq!((1_i64,).values(), [Value::Integer(1)]);
    assert_eq!(
        (1_i64, "two", None::<i64>).values(),
        [
            Value::Integer(1),
            Value::Text("two".to_owned()),
            Value::Null
        ],
    );
    let twelve = (
        1_i64, 2_i64, 3_i64, 4_i64, 5_i64, 6_i64, 7_i64, 8_i64, 9_i64, 10_i64, 11_i64, 12_i64,
    );
    assert_eq!(
        twelve.values(),
        (1..=12).map(Value::Integer).collect::<Vec<_>>()
    );
}

#[test]
fn each_type_is_read_from_its_value_alone() {
    assert_eq!(Value::field(Value::Null), Some(Value::Null));
    assert_eq!(i64::field(Value::Integer(-7)), Some(-7));
    assert_eq!(i64::field(Value::Text("7".to_owned())), None);
    assert_eq!(
        String::field(Value::Text("a".to_owned())),
        Some("a".to_owned())
    );
    assert_eq!(String::field(Value::Bytes(vec![97])), None);
    assert_eq!(Vec::<u8>::field(Value::Bytes(vec![1])), Some(vec![1]));
    assert_eq!(Vec::<u8>::field(Value::Text("a".to_owned())), None);
    assert_eq!(bool::field(Value::Integer(1)), Some(true));
    assert_eq!(bool::field(Value::Integer(0)), Some(false));
    assert_eq!(bool::field(Value::Integer(2)), None);
    assert_eq!(bool::field(Value::Null), None);
    assert_eq!(Option::<i64>::field(Value::Null), Some(None));
    assert_eq!(Option::<i64>::field(Value::Integer(4)), Some(Some(4)));
    assert_eq!(Option::<i64>::field(Value::Text("4".to_owned())), None);
    assert_eq!(Option::<i64>::wanted(), i64::wanted());
}

#[test]
fn a_narrower_integer_is_read_where_it_fits() {
    assert_eq!(i8::field(Value::Integer(-128)), Some(-128));
    assert_eq!(i8::field(Value::Integer(128)), None);
    assert_eq!(i16::field(Value::Integer(32_767)), Some(32_767));
    assert_eq!(i16::field(Value::Integer(32_768)), None);
    assert_eq!(i32::field(Value::Integer(-2_147_483_648)), Some(i32::MIN));
    assert_eq!(i32::field(Value::Integer(2_147_483_648)), None);
    assert_eq!(u8::field(Value::Integer(255)), Some(255));
    assert_eq!(u8::field(Value::Integer(-1)), None);
    assert_eq!(u16::field(Value::Integer(65_536)), None);
    assert_eq!(u32::field(Value::Integer(4_294_967_295)), Some(u32::MAX));
    assert_eq!(u32::field(Value::Integer(-1)), None);
    assert_eq!(
        u64::field(Value::Integer(i64::MAX)),
        Some(9_223_372_036_854_775_807)
    );
    assert_eq!(u64::field(Value::Integer(-1)), None);
    assert_eq!(u64::field(Value::Text("1".to_owned())), None);
    assert_eq!(u8::wanted().to_string(), "an integer that fits a u8");
    assert_eq!(i32::wanted().to_string(), "an integer that fits an i32");
}

#[test]
fn a_row_is_read_as_wide_as_it_is() {
    let row = vec![Value::Integer(1), Value::Text("a".to_owned()), Value::Null];
    assert_eq!(
        <(i64, String, Option<Vec<u8>>)>::row(row.clone()),
        Ok((1, "a".to_owned(), None))
    );
    assert_eq!(Vec::<Value>::row(row.clone()), Ok(row.clone()));
    assert_eq!(
        <(i64, String)>::row(row.clone()),
        Err(SqlError::Width {
            wanted: 2,
            found: 3
        })
    );
    assert_eq!(
        <(i64, String, Option<String>, i64)>::row(row),
        Err(SqlError::Width {
            wanted: 4,
            found: 3
        })
    );
    let twelve: Vec<Value> = (1..=12).map(Value::Integer).collect();
    assert_eq!(
        <(i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64)>::row(twelve),
        Ok((1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12))
    );
}

#[test]
fn a_column_that_does_not_fit_is_refused_by_its_number() {
    let row = vec![Value::Integer(1), Value::Text("secret-4f9a".to_owned())];
    let refused = <(i64, i64)>::row(row).unwrap_err();
    assert_eq!(
        refused,
        SqlError::Unfit {
            column: 2,
            wanted: i64::wanted()
        }
    );
    assert!(!refused.to_string().contains("secret-4f9a"));
    assert!(!format!("{refused:?}").contains("secret-4f9a"));
    assert_eq!(
        <(bool,)>::row(vec![Value::Integer(3)]),
        Err(SqlError::Unfit {
            column: 1,
            wanted: bool::wanted()
        })
    );
}

/// The end of the message by which an error says that a column holds no such
/// thing.
#[test]
fn each_type_says_what_it_is() {
    let said = [
        (Value::wanted(), "a value", "value"),
        (i64::wanted(), "an integer", "integer"),
        (u8::wanted(), "an integer that fits a u8", "fits_a"),
        (bool::wanted(), "1 or 0", "truth"),
        (String::wanted(), "text", "text"),
        (Vec::<u8>::wanted(), "bytes", "bytes"),
    ];
    for (wanted, english, id) in said {
        assert_eq!(wanted.english(), english);
        let id = format!("sql.wanted.{id}");
        assert_eq!(lunarlight_said::Says::said(&wanted).id(), id);
    }
}
