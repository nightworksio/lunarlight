use super::*;
use crate::sql::Dialect;

fn catalog() -> Catalog {
    Catalog::new(Dialect::Sqlite)
        .change(
            "notes.add",
            "INSERT INTO notes (id, body, raw) VALUES (?1, ?2, ?3)",
        )
        .unwrap()
        .query("notes.all", "SELECT id, body FROM notes")
        .unwrap()
}

fn every_value() -> Vec<Value> {
    vec![
        Value::Integer(-7),
        Value::Text("a \"note\"\n".to_owned()),
        Value::Bytes(vec![0, 1, 254]),
    ]
}

fn read(body: &str) -> Result<Vec<Statement>, StoreError> {
    read_request(body.as_bytes(), &catalog(), &Bounds::new())
}

fn refusal(body: &str) -> String {
    let error = read(body).unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused, "{body}");
    error.reason().to_owned()
}

#[test]
fn a_request_names_each_statement_and_writes_each_value_one_way() {
    let values = every_value();
    let body = request([
        ("notes.add", values.as_slice()),
        ("notes.all", &[Value::Null][..0]),
    ]);
    assert_eq!(
        body,
        concat!(
            r#"{"statements":[{"name":"notes.add","values":[{"integer":"-7"},"#,
            r#"{"text":"a \"note\"\n"},{"bytes":"AAH+"}]},"#,
            r#"{"name":"notes.all","values":[]}]}"#
        )
    );
    let statements = read(&body).unwrap();
    assert_eq!(
        statements,
        [
            Statement::change(
                "INSERT INTO notes (id, body, raw) VALUES (?1, ?2, ?3)",
                values
            ),
            Statement::query("SELECT id, body FROM notes", vec![]),
        ]
    );
    let null = request([("notes.add", &[Value::Null, Value::Null, Value::Null][..])]);
    assert_eq!(
        read(&null).unwrap()[0].params,
        [Value::Null, Value::Null, Value::Null]
    );
}

#[test]
fn a_request_written_otherwise_is_refused() {
    for body in [
        "",
        "[]",
        r#"{"statements":{}}"#,
        r#"{"statements":[],"more":1}"#,
        r#"{"other":[]}"#,
        r#"{"statements":[1]}"#,
        r#"{"statements":[{"name":"notes.all"}]}"#,
        r#"{"statements":[{"name":"notes.all","values":[],"sql":"DROP TABLE notes"}]}"#,
        r#"{"statements":[{"name":7,"values":[]}]}"#,
        r#"{"statements":[{"name":"notes.all","values":{}}]}"#,
        r#"{"statements":[{"name":"notes.all","values":[]}],"statements":[]}"#,
    ] {
        let refused = refusal(body);
        let said = refused.starts_with("the request is ") || refused.starts_with("statement 1: ");
        assert!(said, "{body}: {refused}");
    }
    assert!(refusal(r#"{"statements":[]}"#).contains("no statement"));
    let unknown = refusal(r#"{"statements":[{"name":"notes.drop","values":[]}]}"#);
    assert_eq!(unknown, "statement 1: no statement of its name is allowed");
    let few =
        r#"{"statements":[{"name":"notes.all","values":[]},{"name":"notes.add","values":[null]}]}"#;
    assert_eq!(
        refusal(few),
        "statement 2: it is handed 1 values for its 3 parameters"
    );
}

#[test]
fn a_value_is_read_where_it_is_written_as_a_request_writes_one() {
    let with = |value: &str| {
        let body =
            format!(r#"{{"statements":[{{"name":"notes.add","values":[null,null,{value}]}}]}}"#);
        read(&body).map(|mut statements| statements.remove(0).params.remove(2))
    };
    assert_eq!(with(r#"{"integer":"0"}"#), Ok(Value::Integer(0)));
    assert_eq!(
        with(r#"{"integer":"-9223372036854775808"}"#),
        Ok(Value::Integer(i64::MIN))
    );
    assert_eq!(with(r#"{"text":""}"#), Ok(Value::Text(String::new())));
    assert_eq!(with(r#"{"bytes":""}"#), Ok(Value::Bytes(Vec::new())));
    for value in [
        r#"{"integer":"+1"}"#,
        r#"{"integer":"01"}"#,
        r#"{"integer":"-0"}"#,
        r#"{"integer":"9223372036854775808"}"#,
        r#"{"integer":1}"#,
        r#"{"bytes":"AAH"}"#,
        r#"{"bytes":"AA H+"}"#,
        r#"{"text":1}"#,
        r#"{"real":"1.5"}"#,
        r#"{"text":"a","bytes":""}"#,
        "{}",
        "true",
        "1",
        r#""text""#,
    ] {
        let refused = with(value).unwrap_err();
        assert_eq!(
            refused.reason(),
            "statement 1: a value is not written as a remote database's value is",
            "{value}"
        );
    }
}

#[test]
fn a_request_is_read_within_its_bounds() {
    let body = request([("notes.all", &[][..]), ("notes.all", &[][..])]);
    let bounds = Bounds::new();
    let catalog = catalog();
    assert!(read_request(body.as_bytes(), &catalog, &bounds).is_ok());
    let short = bounds.request_bytes(body.len().saturating_sub(1));
    let refused = read_request(body.as_bytes(), &catalog, &short).unwrap_err();
    assert!(
        refused.reason().starts_with("the request is no JSON"),
        "{refused:?}"
    );
    // Each bound is as many as it allows, and one fewer refuses.
    let exact = bounds.request_bytes(body.len()).statements(2);
    assert!(read_request(body.as_bytes(), &catalog, &exact).is_ok());
    let one = bounds.statements(1);
    let refused = read_request(body.as_bytes(), &catalog, &one).unwrap_err();
    assert!(refused.reason().contains("more statements"));
    let values = every_value();
    let added = request([("notes.add", values.as_slice())]);
    assert!(read_request(added.as_bytes(), &catalog, &bounds.values(3)).is_ok());
    let two = bounds.values(2);
    let refused = read_request(added.as_bytes(), &catalog, &two).unwrap_err();
    assert!(refused.reason().contains("more values"));
    let nested = format!("{}{}", "[".repeat(9), "]".repeat(9));
    let deep = format!(r#"{{"statements":[{{"name":"notes.all","values":[{nested}]}}]}}"#);
    assert!(
        read(&deep)
            .unwrap_err()
            .reason()
            .starts_with("the request is no JSON")
    );
}

#[test]
fn an_answer_is_read_as_each_statement_asked_for_it() {
    let answers = [
        Answer::named(
            ["id", "body"],
            vec![vec![Value::Integer(1), Value::Text("hi".to_owned())]],
        ),
        Answer::changed(3),
    ];
    let body = super::answers(&answers);
    assert_eq!(
        body,
        concat!(
            r#"{"answers":[{"names":["id","body"],"rows":[[{"integer":"1"},{"text":"hi"}]],"changed":"0"},"#,
            r#"{"names":[],"rows":[],"changed":"3"}]}"#
        )
    );
    let asked = [Answers::Rows, Answers::Changes];
    let most = usize::MAX;
    assert_eq!(
        read_answers(body.as_bytes(), &asked, most),
        Some(answers.to_vec())
    );
    // The other way round, neither answers as its statement asked.
    let crossed = [Answers::Changes, Answers::Rows];
    assert_eq!(read_answers(body.as_bytes(), &crossed, most), None);
    assert_eq!(read_answers(body.as_bytes(), &[Answers::Rows], most), None);
    assert_eq!(
        read_answers(body.as_bytes(), &asked, body.len().saturating_sub(1)),
        None
    );
    for body in [
        r#"{"answers":{}}"#,
        r#"{"answers":[1]}"#,
        r#"{"answers":[{"names":[],"rows":[]}]}"#,
        r#"{"answers":[{"names":[1],"rows":[],"changed":"0"}]}"#,
        r#"{"answers":[{"names":[],"rows":[1],"changed":"0"}]}"#,
        r#"{"answers":[{"names":[],"rows":[[2]],"changed":"0"}]}"#,
        r#"{"answers":[{"names":[],"rows":{},"changed":"0"}]}"#,
        r#"{"answers":[{"names":[],"rows":[],"changed":0}]}"#,
        r#"{"answers":[{"names":[],"rows":[],"changed":"00"}]}"#,
        r#"{"answers":[{"names":[],"rows":[],"changed":"0"}],"more":1}"#,
    ] {
        assert_eq!(
            read_answers(body.as_bytes(), &[Answers::Rows], most),
            None,
            "{body}"
        );
    }
    // What changed is answered with no names and no rows, and neither of
    // them alone.
    for body in [
        r#"{"answers":[{"names":["id"],"rows":[],"changed":"1"}]}"#,
        r#"{"answers":[{"names":[],"rows":[[]],"changed":"1"}]}"#,
    ] {
        assert_eq!(
            read_answers(body.as_bytes(), &[Answers::Changes], most),
            None,
            "{body}"
        );
    }
}

#[test]
fn an_error_crosses_with_its_kind_its_reason_and_its_codes_alone() {
    let said = Said::new("UNIQUE constraint failed: notes.id, which held 7")
        .with_sqlstate("23505")
        .with_sqlite_code(2067)
        .with_constraint("notes_pkey");
    let refused = StoreError::refused("statement 1: a note of that id is kept").with_said(said);
    let body = error(&refused);
    assert_eq!(
        body,
        concat!(
            r#"{"error":{"kind":"refused","reason":"statement 1: a note of that id is kept","#,
            r#""sqlstate":"23505","sqlite_code":"2067","constraint":"notes_pkey"}}"#
        )
    );
    assert!(!body.contains("held 7"));
    let read = read_error(body.as_bytes(), usize::MAX).unwrap();
    assert_eq!(read.failed(), FailedKind::Refused);
    assert_eq!(read.reason(), "statement 1: a note of that id is kept");
    let said = read.said().unwrap();
    let codes = (said.sqlstate(), said.sqlite_code(), said.constraint());
    assert_eq!(codes, (Some("23505"), Some(2067), Some("notes_pkey")));
    let plain = error(&StoreError::standby("a standby answered"));
    assert_eq!(
        plain,
        r#"{"error":{"kind":"standby","reason":"a standby answered"}}"#
    );
    let read = read_error(plain.as_bytes(), usize::MAX).unwrap();
    assert_eq!(read, StoreError::standby("a standby answered"));
    let only_code = r#"{"error":{"kind":"foreign","reason":"r","sqlite_code":"19"}}"#;
    let read = read_error(only_code.as_bytes(), usize::MAX).unwrap();
    assert_eq!(read.failed(), FailedKind::Foreign);
    assert_eq!(read.said().unwrap().sqlite_code(), Some(19));
    assert_eq!(read.said().unwrap().sqlstate(), None);
    for kind in ["unavailable", "unaddressed"] {
        let body = format!(r#"{{"error":{{"kind":"{kind}","reason":"r"}}}}"#);
        assert_eq!(
            read_error(body.as_bytes(), usize::MAX).unwrap().kind(),
            kind
        );
    }
}

#[test]
fn an_error_written_otherwise_is_none() {
    for body in [
        r#"{"error":{"kind":"lost","reason":"r"}}"#,
        r#"{"error":{"kind":"refused"}}"#,
        r#"{"error":{"reason":"r"}}"#,
        r#"{"error":{"kind":"refused","reason":1}}"#,
        r#"{"error":{"kind":"refused","reason":"r","sqlstate":1}}"#,
        r#"{"error":{"kind":"refused","reason":"r","sqlite_code":"+19"}}"#,
        r#"{"error":{"kind":"refused","reason":"r","detail":"7"}}"#,
        r#"{"error":"refused"}"#,
        r#"{"error":{"kind":"refused","reason":"r"},"more":1}"#,
        "[]",
    ] {
        assert_eq!(read_error(body.as_bytes(), usize::MAX), None, "{body}");
    }
    let body = error(&StoreError::refused("r"));
    assert_eq!(
        read_error(body.as_bytes(), body.len().saturating_sub(1)),
        None
    );
}
