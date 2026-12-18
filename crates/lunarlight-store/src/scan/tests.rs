use super::*;

const BOTH: [Dialect; 2] = [Dialect::Sqlite, Dialect::Postgres];

/// The texts and the statements each is cut into, in the dialects each
/// group names. Every group names SQLite, whose own parser holds the
/// scanner to the same texts in lunarlight-store-sqlite's suite, so a case
/// of SQLite's is written in that file and nowhere else.
const CASES: &str = include_str!("cases.json");

#[test]
fn each_text_is_cut_where_its_case_says_in_each_dialect_it_names() {
    let file: serde_json::Value = serde_json::from_str(CASES).unwrap();
    let groups = file["groups"].as_array().unwrap();
    assert_ne!(groups, &Vec::<serde_json::Value>::new());
    for group in groups {
        let dialects: Vec<Dialect> = group["dialects"]
            .as_array()
            .unwrap()
            .iter()
            .map(|dialect| match dialect.as_str() {
                Some("sqlite") => Dialect::Sqlite,
                Some("postgres") => Dialect::Postgres,
                other => panic!("no dialect is named {other:?}"),
            })
            .collect();
        assert!(dialects.contains(&Dialect::Sqlite), "{}", group["why"]);
        for case in group["cases"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let expected: Vec<&str> = case["statements"]
                .as_array()
                .unwrap()
                .iter()
                .map(|statement| statement.as_str().unwrap())
                .collect();
            for &dialect in &dialects {
                assert_eq!(statements(text, dialect), expected, "{dialect:?}: {text}");
            }
        }
    }
}

#[test]
fn postgres_s_trigger_names_a_function_and_holds_no_body() {
    assert_eq!(
        statements(
            "CREATE TRIGGER t AFTER INSERT ON a EXECUTE FUNCTION f(); SELECT 2",
            Dialect::Postgres
        ),
        [
            "CREATE TRIGGER t AFTER INSERT ON a EXECUTE FUNCTION f()",
            "SELECT 2"
        ],
    );
}

#[test]
fn postgres_reads_its_own_quotes() {
    let postgres = Dialect::Postgres;
    assert_eq!(
        statements(
            "CREATE FUNCTION f() RETURNS int AS $$ SELECT 1; $$ LANGUAGE sql; SELECT 2",
            postgres
        ),
        [
            "CREATE FUNCTION f() RETURNS int AS $$ SELECT 1; $$ LANGUAGE sql",
            "SELECT 2"
        ],
    );
    assert_eq!(
        statements("SELECT $body$ a; $$ b; $body$; SELECT 2", postgres),
        ["SELECT $body$ a; $$ b; $body$", "SELECT 2"],
    );
    assert_eq!(
        statements("SELECT E'it\\'s; fine', e'\\\\'; SELECT 2", postgres),
        ["SELECT E'it\\'s; fine', e'\\\\'", "SELECT 2"],
    );
    assert_eq!(
        statements("SELECT 1 /* a /* b; */ c; */ + 2; SELECT 2", postgres),
        ["SELECT 1 /* a /* b; */ c; */ + 2", "SELECT 2"],
    );
    // A name `e` opens no string.
    assert_eq!(
        statements("SELECT e FROM t; SELECT 2", postgres),
        ["SELECT e FROM t", "SELECT 2"],
    );
    // Space past ASCII is a character of a name, a `$` after it too, and
    // so is a byte order mark.
    assert_eq!(
        statements("SELECT x\u{a0}$$; DROP TABLE t; SELECT $$ $$", postgres),
        ["SELECT x\u{a0}$$", "DROP TABLE t", "SELECT $$ $$"],
    );
    assert_eq!(highest("SELECT x\u{a0}$1, y\u{3000}$2", postgres), 0);
    assert_eq!(
        statements("SELECT \u{feff}$$; SELECT 2 $$", postgres),
        ["SELECT \u{feff}$$", "SELECT 2 $$"],
    );
    assert_eq!(
        statements("SELECT\u{b}1\u{c};\t\r\nSELECT 2", postgres),
        ["SELECT\u{b}1", "SELECT 2"],
    );
    // A line comment ends at a carriage return, as at a line feed.
    assert_eq!(
        statements("SELECT 1 --\r; DROP TABLE t", postgres),
        ["SELECT 1", "DROP TABLE t"],
    );
    assert_eq!(highest("SELECT $1 --x\r, $2", postgres), 2);
    // A bracket and a backquote are characters of their own in Postgres.
    assert_eq!(
        statements("SELECT a[1]; SELECT `b;", postgres),
        ["SELECT a[1]", "SELECT `b"],
    );
}

#[test]
fn a_function_of_postgres_begun_atomic_holds_its_body_whole() {
    let postgres = Dialect::Postgres;
    assert_eq!(
        statements(
            "CREATE FUNCTION f() RETURNS int LANGUAGE sql BEGIN ATOMIC SELECT 1; SELECT 2; END; SELECT 3",
            postgres
        ),
        [
            "CREATE FUNCTION f() RETURNS int LANGUAGE sql BEGIN ATOMIC SELECT 1; SELECT 2; END",
            "SELECT 3"
        ],
    );
    assert_eq!(
        statements(
            "CREATE PROCEDURE p() LANGUAGE sql BEGIN ATOMIC END; SELECT 3",
            postgres
        ),
        [
            "CREATE PROCEDURE p() LANGUAGE sql BEGIN ATOMIC END",
            "SELECT 3"
        ],
    );
    // `ATOMIC` opens no body where an end comes between it and a `BEGIN`.
    assert_eq!(
        statements(
            "CREATE FUNCTION f() BEGIN ATOMIC SELECT begin; atomic END; END; SELECT 2",
            postgres
        ),
        [
            "CREATE FUNCTION f() BEGIN ATOMIC SELECT begin; atomic END; END",
            "SELECT 2"
        ],
    );
    // Nor where no `BEGIN` comes before it.
    assert_eq!(
        statements("SELECT atomic; END", postgres),
        ["SELECT atomic", "END"],
    );
    assert_eq!(
        statements(
            "create or replace function f() returns int language sql begin atomic select 1; end; SELECT 2",
            postgres
        ),
        [
            "create or replace function f() returns int language sql begin atomic select 1; end",
            "SELECT 2"
        ],
    );
    // Nor anywhere but in a function or a procedure made, where `begin` is
    // a column and `atomic` a label.
    assert_eq!(
        statements(
            "SELECT begin atomic FROM t; COMMIT; DROP TABLE t; END",
            postgres
        ),
        [
            "SELECT begin atomic FROM t",
            "COMMIT",
            "DROP TABLE t",
            "END"
        ],
    );
    assert_eq!(
        statements(
            "CREATE VIEW v AS SELECT begin atomic FROM t; SELECT 2",
            postgres
        ),
        ["CREATE VIEW v AS SELECT begin atomic FROM t", "SELECT 2"],
    );
}

#[test]
fn a_statement_that_begins_or_ends_a_transaction_is_told() {
    for dialect in BOTH {
        for statement in [
            "BEGIN",
            "begin immediate",
            "COMMIT",
            "END",
            "ROLLBACK",
            "SAVEPOINT a",
            "RELEASE a",
            "START TRANSACTION",
            "ABORT",
            "-- first\nCOMMIT",
            "PREPARE TRANSACTION 'a'",
            "prepare /* a */ transaction 'a'",
        ] {
            assert!(controls(statement, dialect), "{statement}");
        }
        for statement in [
            "CREATE TABLE begin (id)",
            "SELECT 'COMMIT'",
            "\"END\"",
            "",
            "-- COMMIT",
            "PREPARE q AS SELECT 1",
            "PREPARE",
            "PREPARE \"TRANSACTION\"",
            "SELECT TRANSACTION",
        ] {
            assert!(!controls(statement, dialect), "{statement}");
        }
    }
}

#[test]
fn a_parameter_is_written_as_the_dialect_names_it() {
    let text = "SELECT a FROM t WHERE b = $1 AND c = $2 OR d = $1";
    assert_eq!(
        numbered(text, Dialect::Sqlite),
        (
            "SELECT a FROM t WHERE b = ?1 AND c = ?2 OR d = ?1".to_owned(),
            BTreeSet::from([1, 2])
        ),
    );
    assert_eq!(
        numbered(text, Dialect::Postgres),
        (text.to_owned(), BTreeSet::from([1, 2]))
    );
    assert_eq!(
        numbered("SELECT $01, $10", Dialect::Sqlite),
        ("SELECT ?1, ?10".to_owned(), BTreeSet::from([1, 10])),
    );
    assert_eq!(
        numbered("SELECT 1", Dialect::Sqlite),
        ("SELECT 1".to_owned(), BTreeSet::new())
    );
}

#[test]
fn a_dollar_that_is_text_names_no_parameter() {
    for dialect in BOTH {
        let text = "SELECT '$1', \"$2\", a$3 -- $4\n /* $5 */ FROM t";
        assert_eq!(numbered(text, dialect), (text.to_owned(), BTreeSet::new()));
    }
    let text = "SELECT $$ $1 $$, $tag$ $2 $tag$, E'\\' $3'";
    assert_eq!(
        numbered(text, Dialect::Postgres),
        (text.to_owned(), BTreeSet::new())
    );
    // SQLite has no dollar quotes, so its `$$ $1 $$` names one, and `$name`
    // is a parameter of its own that is not numbered.
    assert_eq!(
        numbered("SELECT $$ $1 $$, $name", Dialect::Sqlite),
        ("SELECT $$ ?1 $$, $name".to_owned(), BTreeSet::from([1])),
    );
}

#[test]
fn a_number_past_the_largest_names_the_largest() {
    let (_, named) = numbered("SELECT $99999999999999999999999", Dialect::Postgres);
    assert_eq!(named, BTreeSet::from([usize::MAX]));
    assert_eq!(number("0"), 0);
    assert_eq!(number("907"), 907);
}

#[test]
fn a_parameter_past_ascii_is_read_whole() {
    assert_eq!(
        numbered("SELECT \u{e9}$1, $1\u{e9}", Dialect::Postgres).1,
        BTreeSet::from([1])
    );
    // SQLite reads `$1é` as a name of its own, which no number names.
    assert_eq!(
        numbered("SELECT \u{e9}$1, $1\u{e9}", Dialect::Sqlite).1,
        BTreeSet::new()
    );
    for dialect in BOTH {
        assert_eq!(highest("SELECT 1 \u{2713} $2", dialect), 2);
    }
}

#[test]
fn a_parameter_of_sqlite_s_is_read_as_a_name_of_tcl_s() {
    fn spans(sql: &str) -> Vec<(&str, Lexeme<'_>)> {
        Tokens::new(sql, Dialect::Sqlite)
            .map(|token| (&sql[token.start..token.end], token.kind))
            .collect()
    }
    assert_eq!(
        spans("$a(') ; x"),
        [
            ("$a(')", Lexeme::Other),
            (";", Lexeme::End),
            ("x", Lexeme::Word("x"))
        ],
    );
    assert_eq!(
        spans(":b(;) @c::d(x;y) #e $f::"),
        [
            (":b(;)", Lexeme::Other),
            ("@c::d(x;y)", Lexeme::Other),
            ("#e", Lexeme::Other),
            ("$f::", Lexeme::Other),
        ],
    );
    // `$` and digits alone is numbered, and with more of a name it is not.
    assert_eq!(
        spans("$12 $1a $1(x) $1::"),
        [
            ("$12", Lexeme::Dollar(12)),
            ("$1a", Lexeme::Other),
            ("$1(x)", Lexeme::Other),
            ("$1::", Lexeme::Other),
        ],
    );
    // The `(` part ends at space, a NUL or the end, short of a `)`.
    assert_eq!(
        spans("$a(x y)"),
        [
            ("$a(x", Lexeme::Other),
            ("y", Lexeme::Word("y")),
            (")", Lexeme::Other)
        ],
    );
    assert_eq!(
        spans("$a(x\ty"),
        [("$a(x", Lexeme::Other), ("y", Lexeme::Word("y"))],
    );
    assert_eq!(
        spans("$a(x\0;"),
        [
            ("$a(x", Lexeme::Other),
            ("\0", Lexeme::Other),
            (";", Lexeme::End)
        ],
    );
    assert_eq!(spans("$a(x;"), [("$a(x;", Lexeme::Other)]);
    // With no name before it, a `(` is no part of the parameter.
    assert_eq!(
        spans("@('x')"),
        [
            ("@", Lexeme::Other),
            ("(", Lexeme::Other),
            ("'x'", Lexeme::Other),
            (")", Lexeme::Other),
        ],
    );
    assert_eq!(
        spans("$::(x)"),
        [
            ("$::", Lexeme::Other),
            ("(", Lexeme::Other),
            ("x", Lexeme::Word("x")),
            (")", Lexeme::Other),
        ],
    );
    // A name past ASCII is one, as SQLite reads every byte past it.
    assert_eq!(
        spans(":\u{e9}(\u{2713})"),
        [(":\u{e9}(\u{2713})", Lexeme::Other)]
    );
    // In Postgres each is an operator of its own.
    let kinds: Vec<Lexeme<'_>> = Tokens::new(":b(;)", Dialect::Postgres)
        .map(|token| token.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            Lexeme::Other,
            Lexeme::Word("b"),
            Lexeme::Other,
            Lexeme::End,
            Lexeme::Other
        ]
    );
    // SQLite is handed a name it reads as one, and no number in it.
    assert_eq!(
        numbered("SELECT $1(x), $2::a, $3", Dialect::Sqlite),
        ("SELECT $1(x), $2::a, ?3".to_owned(), BTreeSet::from([3])),
    );
}

#[test]
fn each_token_covers_its_own_bytes() {
    let tokens: Vec<Token<'_>> = Tokens::new("SELECT  $2;", Dialect::Sqlite).collect();
    assert_eq!(
        tokens,
        [
            Token {
                start: 0,
                end: 6,
                kind: Lexeme::Word("SELECT")
            },
            Token {
                start: 8,
                end: 10,
                kind: Lexeme::Dollar(2)
            },
            Token {
                start: 10,
                end: 11,
                kind: Lexeme::End
            },
        ],
    );
}

/// The highest `$n` that `sql` names: how many parameters Postgres gives
/// it.
fn highest(sql: &str, dialect: Dialect) -> usize {
    Tokens::new(sql, dialect)
        .filter_map(|token| match token.kind {
            Lexeme::Dollar(number) => Some(number),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn a_text_of_postgres_has_as_many_parameters_as_the_highest_it_names() {
    for (sql, parameters) in [
        ("SELECT 1", 0),
        ("", 0),
        ("INSERT INTO notes VALUES ($1, $2)", 2),
        ("INSERT INTO notes VALUES ($2, $1, $2)", 2),
        ("SELECT $10", 10),
        ("SELECT $2", 2),
        ("SELECT 'a' || $1", 1),
        ("SELECT $1::bigint, CAST($3 AS TEXT)", 3),
        ("SELECT x.y FROM notes x WHERE x.id=$1", 1),
    ] {
        assert_eq!(highest(sql, Dialect::Postgres), parameters, "{sql}");
    }
}

#[test]
fn a_dollar_in_a_string_a_name_or_a_comment_of_postgres_is_no_parameter() {
    for (sql, parameters) in [
        ("SELECT '$1', \"$2\"", 0),
        ("SELECT 'it''s $1', \"a\"\"$2\"", 0),
        ("SELECT E'\\'$1', e'\\\\' || $2", 2),
        ("SELECT '\\' || $1", 1),
        ("SELECT 1 -- $1\n, $2", 2),
        ("SELECT 1 -- $1", 0),
        ("SELECT /* $1 /* $2 */ $3 */ $4", 4),
        ("SELECT /* $1 /* $2 */ $3", 0),
        ("SELECT /**/ $1, /*/ $2 */ $3", 3),
        ("SELECT $$ $1 $$, $tag$ $2 $$ $3 $tag$, $4", 4),
        ("SELECT $a$ $1", 0),
        ("SELECT a$1, h\u{e9}llo$2, _$3 FROM notes", 0),
        ("SELECT 1$1", 0),
        ("SELECT 'unclosed $1", 0),
        ("SELECT \"unclosed $1", 0),
        ("SELECT $", 0),
        ("SELECT $ 1, $a", 0),
        ("SELECT U&'d\\0061t$1', B'1', X'$2' || $3", 3),
        ("SELECT date'2020-01-01' + $1", 1),
        ("SELECT `$1` || [$2] || $3", 3),
        // A bracket of Postgres's is a subscript, and quotes nothing.
        ("SELECT a[$1:$2]", 2),
        // A quote written twice is one inside the string, where a
        // backslash still takes the character after it.
        ("SELECT E'a''b\\'c', $1", 1),
    ] {
        assert_eq!(highest(sql, Dialect::Postgres), parameters, "{sql}");
    }
}

#[test]
fn a_number_past_the_most_is_the_most() {
    assert_eq!(
        highest("SELECT $1, $99999999999999999999999999", Dialect::Postgres),
        usize::MAX
    );
    assert_eq!(number("007"), 7);
}

#[test]
fn a_question_mark_and_digits_is_a_numbered_parameter_of_sqlite_alone() {
    fn kinds(sql: &str, dialect: Dialect) -> Vec<Lexeme<'_>> {
        Tokens::new(sql, dialect).map(|token| token.kind).collect()
    }
    assert_eq!(
        kinds("?12 ?07 ? '?3' a?4", Dialect::Sqlite),
        [
            Lexeme::Question(12),
            Lexeme::Question(7),
            Lexeme::Other,
            Lexeme::Other,
            Lexeme::Word("a"),
            Lexeme::Question(4),
        ],
    );
    // In Postgres a `?` is an operator, and the digits a number.
    assert_eq!(
        kinds("?1", Dialect::Postgres),
        [Lexeme::Other, Lexeme::Word("1")]
    );
    // A `?` is left as it is, and numbered by nothing.
    assert_eq!(
        numbered("SELECT ?1, $2", Dialect::Sqlite),
        ("SELECT ?1, ?2".to_owned(), BTreeSet::from([2])),
    );
    assert_eq!(
        kinds("?99999999999999999999999", Dialect::Sqlite),
        [Lexeme::Question(usize::MAX)]
    );
}

#[test]
fn a_keyword_is_read_in_any_case_and_only_as_a_word() {
    fn first(sql: &str) -> Token<'_> {
        Tokens::new(sql, Dialect::Sqlite).next().unwrap()
    }
    assert!(first("select 1").is("SELECT"));
    assert!(first("SeLeCt").is("select"));
    assert!(!first("'select'").is("select"));
    assert!(!first("selects").is("select"));
}

#[test]
fn the_tokens_show_no_text() {
    let mut tokens = Tokens::new("INSERT INTO keys VALUES ('tok-4f9a')", Dialect::Postgres);
    tokens.next();
    let shown = format!("{tokens:?}");
    assert!(!shown.contains("tok-4f9a"), "{shown}");
    assert!(!shown.contains("INSERT"), "{shown}");
    assert_eq!(shown, "Tokens { dialect: Postgres, at: 6, .. }");
}
