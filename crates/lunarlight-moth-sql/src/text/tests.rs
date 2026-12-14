use super::*;

const BOTH: [Dialect; 2] = [Dialect::Sqlite, Dialect::Postgres];

#[test]
fn a_text_is_cut_where_each_statement_ends() {
    for dialect in BOTH {
        assert_eq!(
            statements("CREATE TABLE a (id INTEGER);\nCREATE TABLE b (id INTEGER);\n", dialect),
            ["CREATE TABLE a (id INTEGER)", "CREATE TABLE b (id INTEGER)"],
        );
        assert_eq!(statements("SELECT 1", dialect), ["SELECT 1"]);
        assert_eq!(statements(";; SELECT 1 ;; SELECT 2 ;", dialect), ["SELECT 1", "SELECT 2"]);
    }
}

#[test]
fn a_text_of_nothing_but_space_and_comments_holds_no_statement() {
    for dialect in BOTH {
        for text in ["", " \n", ";", "-- nothing", "/* nothing */ ;", "-- a\n;\n/* b */"] {
            assert!(statements(text, dialect).is_empty(), "{text}");
        }
    }
}

#[test]
fn the_comments_around_a_statement_are_left_out_and_those_inside_kept() {
    for dialect in BOTH {
        assert_eq!(
            statements("-- notes\nSELECT 1 /* one */ , 2 -- two\n; /* after */", dialect),
            ["SELECT 1 /* one */ , 2"],
        );
    }
}

#[test]
fn an_end_inside_a_string_a_name_or_a_comment_ends_nothing() {
    for dialect in BOTH {
        let text = "SELECT 'a;b', 'it''s; fine', \"c;d\" -- e;f\n, 1 /* g;h */; SELECT 2";
        assert_eq!(
            statements(text, dialect),
            [
                "SELECT 'a;b', 'it''s; fine', \"c;d\" -- e;f\n, 1",
                "SELECT 2"
            ],
        );
    }
    assert_eq!(
        statements("SELECT `a;b`, [c;d]; SELECT 2", Dialect::Sqlite),
        ["SELECT `a;b`, [c;d]", "SELECT 2"],
    );
}

#[test]
fn a_quote_that_is_not_closed_runs_to_the_end_of_the_text() {
    for dialect in BOTH {
        assert_eq!(
            statements("SELECT 'open; SELECT 2", dialect),
            ["SELECT 'open; SELECT 2"]
        );
        assert_eq!(statements("SELECT 1 /* open; SELECT 2", dialect), ["SELECT 1"]);
    }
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
    // A bracket and a backquote are characters of their own in Postgres.
    assert_eq!(
        statements("SELECT a[1]; SELECT `b;", postgres),
        ["SELECT a[1]", "SELECT `b"],
    );
}

#[test]
fn sqlite_reads_its_own_quotes() {
    let sqlite = Dialect::Sqlite;
    // A comment of SQLite's ends at its first close, and a dollar opens no
    // body.
    assert_eq!(
        statements("SELECT 1 /* a /* b */; SELECT 2", sqlite),
        ["SELECT 1", "SELECT 2"],
    );
    assert_eq!(
        statements("SELECT $$; SELECT 2", sqlite),
        ["SELECT $$", "SELECT 2"]
    );
    // A name in brackets ends at its first close.
    assert_eq!(
        statements("SELECT [a]]; SELECT 2", sqlite),
        ["SELECT [a]]", "SELECT 2"],
    );
    // A backslash takes nothing as its own in SQLite's strings.
    assert_eq!(
        statements("SELECT E'a\\'; SELECT 2", sqlite),
        ["SELECT E'a\\'", "SELECT 2"],
    );
}

#[test]
fn a_trigger_of_sqlite_holds_its_body_whole() {
    let sqlite = Dialect::Sqlite;
    for (text, first) in [
        (
            "CREATE TRIGGER t AFTER INSERT ON a BEGIN DELETE FROM b; DELETE FROM c; END; SELECT 2",
            "CREATE TRIGGER t AFTER INSERT ON a BEGIN DELETE FROM b; DELETE FROM c; END",
        ),
        (
            "create temp trigger t after insert on a begin delete from b; end ; SELECT 2",
            "create temp trigger t after insert on a begin delete from b; end",
        ),
        (
            "CREATE TEMPORARY TRIGGER t AFTER INSERT ON a BEGIN SELECT CASE 1 WHEN 1 THEN 2 END; END; SELECT 2",
            "CREATE TEMPORARY TRIGGER t AFTER INSERT ON a BEGIN SELECT CASE 1 WHEN 1 THEN 2 END; END",
        ),
    ] {
        assert_eq!(statements(text, sqlite), [first, "SELECT 2"], "{text}");
    }
    // A table or a column named so, and a trigger dropped, hold no body.
    assert_eq!(
        statements("SELECT trigger FROM t; SELECT 2", sqlite),
        ["SELECT trigger FROM t", "SELECT 2"],
    );
    assert_eq!(
        statements("CREATE TABLE trigger (id); SELECT 2", sqlite),
        ["CREATE TABLE trigger (id)", "SELECT 2"],
    );
    assert_eq!(
        statements("DROP TRIGGER t; SELECT 2", sqlite),
        ["DROP TRIGGER t", "SELECT 2"],
    );
    // Postgres's trigger names a function, and holds no body.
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
        ["CREATE PROCEDURE p() LANGUAGE sql BEGIN ATOMIC END", "SELECT 3"],
    );
    // SQLite has no such body.
    assert_eq!(
        statements("SELECT begin atomic; END; SELECT 3", Dialect::Sqlite),
        ["SELECT begin atomic", "END", "SELECT 3"],
    );
    // Nor is `ATOMIC` one where an end comes between it and a `BEGIN`.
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
        ] {
            assert!(controls(statement, dialect), "{statement}");
        }
        for statement in [
            "CREATE TABLE begin (id)",
            "SELECT 'COMMIT'",
            "\"END\"",
            "",
            "-- COMMIT",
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
fn text_past_ascii_is_read_whole() {
    for dialect in BOTH {
        assert_eq!(
            statements("SELECT 'h\u{e9}llo; \u{2713}' AS n\u{e4}me; SELECT 2", dialect),
            ["SELECT 'h\u{e9}llo; \u{2713}' AS n\u{e4}me", "SELECT 2"],
        );
        assert_eq!(
            numbered("SELECT \u{e9}$1, $1\u{e9}", dialect).1,
            BTreeSet::from([1])
        );
    }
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
                kind: Kind::Word("SELECT")
            },
            Token {
                start: 8,
                end: 10,
                kind: Kind::Parameter(2)
            },
            Token {
                start: 10,
                end: 11,
                kind: Kind::End
            },
        ],
    );
}
