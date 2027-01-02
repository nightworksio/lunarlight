use super::*;

/// A scope of Rust's members, which tells names apart by every byte.
fn members() -> Scope {
    Scope::new(Language::Rust, Place::Member)
}

/// The name `scope` numbers `name` to, which is its own source.
fn number(scope: &mut Scope, name: &str, casing: Casing) -> String {
    scope.numbered(name, casing, name).unwrap().into_name()
}

fn empty(source: &str) -> ScopeError {
    ScopeError::Empty {
        source: source.to_owned(),
    }
}

fn taken(name: &str, first: &str, source: &str) -> ScopeError {
    ScopeError::Taken {
        name: name.to_owned(),
        first: first.to_owned(),
        source: source.to_owned(),
    }
}

fn reserved(name: &str, source: &str) -> ScopeError {
    ScopeError::Reserved {
        name: name.to_owned(),
        source: source.to_owned(),
    }
}

fn malformed(name: &str, source: &str) -> ScopeError {
    ScopeError::Malformed {
        name: name.to_owned(),
        source: source.to_owned(),
        held: None,
    }
}

/// The refusal of a `text` that holds `held`, which a name would leave out.
fn holding(text: &str, source: &str, held: char) -> ScopeError {
    ScopeError::Malformed {
        name: text.to_owned(),
        source: source.to_owned(),
        held: Some(held),
    }
}

fn long(name: &str, source: &str, most: usize) -> ScopeError {
    ScopeError::Long {
        name: name.to_owned(),
        source: source.to_owned(),
        most,
    }
}

fn full(source: &str, most: usize) -> ScopeError {
    ScopeError::Full {
        source: source.to_owned(),
        most,
    }
}

#[test]
fn a_scope_says_what_it_is_of() {
    let scope = Scope::new(Language::Php, Place::Variable);
    assert_eq!(scope.language(), Language::Php);
    assert_eq!(scope.place(), Place::Variable);
    let scope = Scope::folded(Language::Python, Place::Type);
    assert_eq!(scope.language(), Language::Python);
    assert_eq!(scope.place(), Place::Type);
}

#[test]
fn only_the_types_and_functions_of_php_fold_case_unasked() {
    for language in Language::ALL {
        for place in Place::ALL {
            let folds = language == Language::Php && matches!(place, Place::Type | Place::Function);
            assert_eq!(
                Scope::new(language, place).folds(),
                folds,
                "{language:?} {place:?}"
            );
            assert!(
                Scope::folded(language, place).folds(),
                "{language:?} {place:?}"
            );
        }
    }
}

#[test]
fn a_free_name_is_taken_as_it_is_and_yields_to_nothing() {
    let mut scope = members();
    let named = scope.numbered("user_id", Casing::Snake, "user-id").unwrap();
    assert_eq!(named.name(), "user_id");
    assert_eq!(named.wanted(), None);
    assert_eq!(named.first(), None);
    assert_eq!(named.into_name(), "user_id");
}

#[test]
fn a_taken_name_has_the_first_number_from_two_that_frees_it() {
    let mut scope = members();
    assert_eq!(number(&mut scope, "id", Casing::Snake), "id");
    let second = scope.numbered("id", Casing::Snake, "ID").unwrap();
    assert_eq!(second.name(), "id_2");
    assert_eq!(second.wanted(), Some("id"));
    assert_eq!(second.first(), Some("id"));
    let third = scope.numbered("id", Casing::Snake, "Id").unwrap();
    assert_eq!(third.name(), "id_3");
    assert_eq!(third.wanted(), Some("id"));
    assert_eq!(third.first(), Some("id"));
}

#[test]
fn what_a_name_yielded_to_is_the_name_wanted_and_the_source_that_has_it() {
    let mut scope = members();
    scope.numbered("pet", Casing::Snake, "the first").unwrap();
    let second = scope.numbered("pet", Casing::Snake, "the second").unwrap();
    assert_eq!(second.name(), "pet_2");
    assert_eq!(second.wanted(), Some("pet"));
    assert_eq!(second.first(), Some("the first"));
}

#[test]
fn a_number_that_is_taken_as_a_name_is_passed_over() {
    let mut scope = members();
    assert_eq!(number(&mut scope, "id_2", Casing::Snake), "id_2");
    assert_eq!(number(&mut scope, "id", Casing::Snake), "id");
    let third = scope.numbered("id", Casing::Snake, "again").unwrap();
    assert_eq!(third.name(), "id_3");
    // It yielded to the name it wanted, not to the number it passed over.
    assert_eq!(third.wanted(), Some("id"));
    assert_eq!(third.first(), Some("id"));
}

#[test]
fn the_number_is_a_word_joined_as_the_casing_joins_one() {
    let cases = [
        (Casing::Snake, "user_id", "user_id_2"),
        (Casing::ScreamingSnake, "USER_ID", "USER_ID_2"),
        (Casing::Camel, "userId", "userId2"),
        (Casing::Pascal, "UserId", "UserId2"),
        // Two words of one letter are one run of capitals, which casing the
        // name again would lower.
        (Casing::Pascal, "XY", "XY2"),
        (Casing::Pascal, "V1", "V1_2"),
        (Casing::Camel, "v1", "v1_2"),
        (Casing::Snake, "v1", "v1_2"),
    ];
    for (casing, name, numbered) in cases {
        let mut scope = Scope::new(Language::Rust, Place::Type);
        assert_eq!(number(&mut scope, name, casing), name);
        assert_eq!(number(&mut scope, name, casing), numbered, "{casing:?}");
    }
}

#[test]
fn a_name_is_numbered_as_it_is_written_for_the_language() {
    let mut scope = members();
    assert_eq!(number(&mut scope, "type", Casing::Snake), "r#type");
    // The number makes a name that is no keyword, so it is not raw.
    assert_eq!(number(&mut scope, "type", Casing::Snake), "type_2");
    assert_eq!(number(&mut scope, "self", Casing::Snake), "self_");
    assert_eq!(number(&mut scope, "2fa", Casing::Snake), "_2fa");
    let second = scope.numbered("2fa", Casing::Snake, "2FA").unwrap();
    assert_eq!(second.name(), "_2fa_2");
    assert_eq!(second.wanted(), Some("_2fa"));

    let mut scope = Scope::new(Language::Php, Place::Type);
    assert_eq!(number(&mut scope, "List", Casing::Pascal), "List_");
    assert_eq!(number(&mut scope, "List", Casing::Pascal), "List2");
}

#[test]
fn a_name_the_caller_keeps_has_an_underscore_after_it() {
    let mut scope = Scope::new(Language::Python, Place::Member).keeping(&["list", "int"]);
    assert_eq!(number(&mut scope, "list", Casing::Snake), "list_");
    assert_eq!(number(&mut scope, "int", Casing::Snake), "int_");
    assert_eq!(number(&mut scope, "lists", Casing::Snake), "lists");
    assert_eq!(number(&mut scope, "list", Casing::Snake), "list_2");
    assert_eq!(
        scope.reported("int", Casing::Snake, "Int").unwrap_err(),
        reserved("int", "Int")
    );
    // A scope that keeps nothing takes the same names as they are.
    let mut scope = Scope::new(Language::Python, Place::Member);
    assert_eq!(number(&mut scope, "list", Casing::Snake), "list");
}

#[test]
fn names_kept_are_compared_as_the_scope_compares_names() {
    let mut exact = Scope::new(Language::Rust, Place::Type).keeping(&["Helper"]);
    assert_eq!(number(&mut exact, "HELPER", Casing::Pascal), "HELPER");
    assert_eq!(number(&mut exact, "Helper", Casing::Pascal), "Helper_");
    let mut folded = Scope::folded(Language::Rust, Place::Type).keeping(&["Helper"]);
    assert_eq!(number(&mut folded, "HELPER", Casing::Pascal), "HELPER_");
    assert_eq!(
        folded
            .reported("helper", Casing::Snake, "helper")
            .unwrap_err(),
        reserved("helper", "helper")
    );
}

#[test]
fn names_that_differ_in_case_are_two_where_the_language_tells_them_apart() {
    for (language, place) in [
        (Language::Rust, Place::Type),
        (Language::TypeScript, Place::Type),
        (Language::Python, Place::Type),
        (Language::Php, Place::Member),
        (Language::Php, Place::Variable),
    ] {
        let mut scope = Scope::new(language, place);
        assert_eq!(number(&mut scope, "Ab", Casing::Pascal), "Ab");
        assert_eq!(number(&mut scope, "AB", Casing::Pascal), "AB");
        let third = scope.reported("a b", Casing::Camel, "a b").unwrap();
        assert_eq!(third.name(), "aB");
    }
}

#[test]
fn names_that_differ_in_case_are_one_where_the_scope_folds_it() {
    for mut scope in [
        Scope::new(Language::Php, Place::Type),
        Scope::new(Language::Php, Place::Function),
        Scope::folded(Language::Rust, Place::Type),
        Scope::folded(Language::Php, Place::Member),
    ] {
        assert_eq!(number(&mut scope, "Ab", Casing::Pascal), "Ab");
        let second = scope.numbered("AB", Casing::Pascal, "a b").unwrap();
        assert_eq!(second.name(), "AB2");
        assert_eq!(second.wanted(), Some("AB"));
        assert_eq!(second.first(), Some("Ab"));
        assert_eq!(
            scope.reported("a-b", Casing::Camel, "a-b").unwrap_err(),
            taken("aB", "Ab", "a-b")
        );
        // A number another name has in another case is taken too.
        assert_eq!(number(&mut scope, "ab", Casing::Pascal), "ab3");
    }
}

#[test]
fn a_name_of_nothing_is_empty_in_both_calls() {
    let mut scope = members();
    assert_eq!(
        scope.numbered("", Casing::Snake, "--").unwrap_err(),
        empty("--")
    );
    assert_eq!(
        scope.reported("", Casing::Snake, "++").unwrap_err(),
        empty("++")
    );
}

#[test]
fn a_text_without_a_word_is_reported_empty() {
    let mut scope = members();
    for text in ["...", "_", " ", "\u{2026}", "\u{a0}\u{2013}", "-_-"] {
        for casing in [Casing::Snake, Casing::Pascal, Casing::Kebab] {
            assert_eq!(
                scope.reported(text, casing, text).unwrap_err(),
                empty(text),
                "{text:?}"
            );
        }
    }
    // Nothing was taken for any of them.
    assert!(scope.taken.is_empty());
}

#[test]
fn a_text_that_is_reported_is_cased_here() {
    for (text, casing, name) in [
        ("a.b", Casing::Snake, "a_b"),
        ("a_b", Casing::Snake, "a_b"),
        ("A B", Casing::Snake, "a_b"),
        ("a.b", Casing::ScreamingSnake, "A_B"),
        ("user-id", Casing::Camel, "userId"),
        ("user id", Casing::Pascal, "UserId"),
        ("v1 2", Casing::Pascal, "V1_2"),
        ("HTTPServer", Casing::Snake, "http_server"),
        ("r#type", Casing::Snake, "r_type"),
        ("a$", Casing::Snake, "a"),
        ("a\n", Casing::Snake, "a"),
        // What ends a word beyond ASCII ends one and is in no name.
        ("caf\u{2026}", Casing::Snake, "caf"),
        ("a\u{200d}b", Casing::Snake, "a_b"),
    ] {
        let mut scope = Scope::new(Language::Python, Place::Member);
        let named = scope.reported(text, casing, "told").unwrap();
        assert_eq!(named.name(), name, "{text:?}");
        assert_eq!(named.clone().into_name(), name);
        // A name that is reported yielded to none.
        assert_eq!((named.wanted(), named.first()), (None, None));
        // It is the name the scope holds for the source.
        assert_eq!(
            scope.reported(text, casing, "again").unwrap_err(),
            taken(name, "told", "again")
        );
    }
}

#[test]
fn a_name_that_holds_what_no_name_holds_is_malformed_where_it_is_numbered() {
    for name in [
        "a-b",
        "a b",
        "a.b",
        "caf\u{e9}",
        "a$",
        "r#type",
        "\u{430}",
        "a\n",
    ] {
        let mut scope = Scope::new(Language::TypeScript, Place::Variable);
        assert_eq!(
            scope.numbered(name, Casing::Camel, "said").unwrap_err(),
            malformed(name, "said"),
            "{name:?}"
        );
    }
    let mut scope = members();
    assert_eq!(number(&mut scope, "a_b9", Casing::Snake), "a_b9");
    assert_eq!(number(&mut scope, "_Z0", Casing::Snake), "_Z0");
}

#[test]
fn a_digit_first_is_respelled_where_numbered_and_malformed_where_reported() {
    let mut scope = members();
    assert_eq!(number(&mut scope, "9lives", Casing::Snake), "_9lives");
    assert_eq!(
        scope
            .reported("9lives", Casing::Snake, "9 lives")
            .unwrap_err(),
        malformed("9lives", "9 lives")
    );
    // A digit that leads the first word leads the name.
    assert_eq!(
        scope
            .reported("9 lives", Casing::Snake, "9 lives")
            .unwrap_err(),
        malformed("9_lives", "9 lives")
    );
    for casing in [Casing::Camel, Casing::Pascal, Casing::ScreamingSnake] {
        assert_eq!(
            scope.reported("0", casing, "zero").unwrap_err(),
            malformed("0", "zero")
        );
    }
    scope.reported("lives9", Casing::Snake, "lives 9").unwrap();
    scope.reported("a 9", Casing::Snake, "a 9").unwrap();
}

#[test]
fn no_name_is_in_kebab_case() {
    let mut scope = members();
    assert_eq!(
        scope.numbered("user", Casing::Kebab, "User").unwrap_err(),
        malformed("user", "User")
    );
    assert_eq!(
        scope.reported("User", Casing::Kebab, "User").unwrap_err(),
        malformed("user", "User")
    );
    assert_eq!(
        scope
            .reported("user id", Casing::Kebab, "user id")
            .unwrap_err(),
        malformed("user-id", "user id")
    );
    // Nothing was taken for any of them.
    assert_eq!(number(&mut scope, "user", Casing::Snake), "user");
}

#[test]
fn a_word_the_language_keeps_is_reported_and_not_respelled() {
    let mut scope = members();
    assert_eq!(
        scope.reported("Type", Casing::Snake, "Type").unwrap_err(),
        reserved("type", "Type")
    );
    scope.reported("Kind", Casing::Snake, "Kind").unwrap();
    // Nothing is respelled: the word in another case is a name.
    let named = scope.reported("type", Casing::Pascal, "type").unwrap();
    assert_eq!(named.name(), "Type");
    let mut scope = Scope::new(Language::Php, Place::Type);
    assert_eq!(
        scope
            .reported("list", Casing::ScreamingSnake, "list")
            .unwrap_err(),
        reserved("LIST", "list")
    );
    // A property of TypeScript can be `class`, and a variable cannot.
    let mut scope = Scope::new(Language::TypeScript, Place::Member);
    scope.reported("class", Casing::Snake, "class").unwrap();
    let mut scope = Scope::new(Language::TypeScript, Place::Variable);
    assert_eq!(
        scope.reported("class", Casing::Snake, "class").unwrap_err(),
        reserved("class", "class")
    );
}

#[test]
fn two_sources_of_one_name_are_reported_with_both() {
    let mut scope = members();
    let first = scope.reported("user-id", Casing::Snake, "user-id").unwrap();
    assert_eq!(first.name(), "user_id");
    assert_eq!(
        scope
            .reported("userId", Casing::Snake, "userId")
            .unwrap_err(),
        taken("user_id", "user-id", "userId")
    );
    // The second took nothing, so the first still has the name.
    assert_eq!(
        scope
            .reported("UserID", Casing::Snake, "UserID")
            .unwrap_err(),
        taken("user_id", "user-id", "UserID")
    );
}

#[test]
fn two_spellings_of_one_key_clash_in_each_place_a_key_is_named_in() {
    for (language, place, casing, name) in [
        (Language::Rust, Place::Function, Casing::Snake, "a_b"),
        (Language::Rust, Place::Variable, Casing::Snake, "a_b"),
        (Language::Php, Place::Member, Casing::ScreamingSnake, "A_B"),
    ] {
        let mut scope = Scope::new(language, place);
        assert_eq!(scope.reported("a.b", casing, "a.b").unwrap().name(), name);
        assert_eq!(
            scope.reported("a_b", casing, "a_b").unwrap_err(),
            taken(name, "a.b", "a_b")
        );
    }
}

#[test]
fn a_text_that_holds_what_a_name_would_lose_is_malformed_with_the_first_of_them() {
    let mut scope = members();
    for (text, held) in [
        ("caf\u{e9}", '\u{e9}'),
        ("\u{438}\u{43c}\u{44f}", '\u{438}'),
        ("\u{540d}\u{524d}", '\u{540d}'),
        ("cafe\u{301}", '\u{301}'),
        ("a \u{661}", '\u{661}'),
        ("a\u{1d400}", '\u{1d400}'),
        // The first of several, whatever stands before it and after.
        ("a\u{2026}\u{431}\u{e9}", '\u{431}'),
        ("\u{e9}\u{431}", '\u{e9}'),
        // One alone, which gives no word either.
        ("\u{e9}", '\u{e9}'),
    ] {
        for casing in [Casing::Snake, Casing::Pascal, Casing::Kebab] {
            assert_eq!(
                scope.reported(text, casing, "said").unwrap_err(),
                holding(text, "said", held),
                "{text:?}"
            );
        }
    }
    assert!(scope.taken.is_empty());
}

#[test]
fn what_ends_a_word_beyond_ascii_ends_one_as_a_full_stop_does() {
    for (text, name) in [
        ("It\u{2019}s done\u{2026}", "it_s_done"),
        ("a \u{2013} b", "a_b"),
        ("a\u{a0}b", "a_b"),
        ("a.b", "a_b"),
    ] {
        let named = members().reported(text, Casing::Snake, text).unwrap();
        assert_eq!(named.name(), name, "{text:?}");
    }
}

#[test]
fn a_name_that_is_numbered_is_held_to_ascii_with_no_character_named() {
    let mut scope = members();
    assert_eq!(
        scope
            .numbered("caf\u{e9}", Casing::Snake, "said")
            .unwrap_err(),
        malformed("caf\u{e9}", "said")
    );
}

#[test]
fn a_call_that_is_refused_leaves_the_scope_as_it_was() {
    let mut scope = Scope::new(Language::Rust, Place::Function)
        .keeping(&["helper"])
        .bounded(2, 6);
    scope.reported("a.b", Casing::Snake, "a.b").unwrap();
    let before = scope.clone();
    for (text, casing, refused) in [
        ("...", Casing::Snake, empty("s")),
        (
            "caf\u{e9}",
            Casing::Snake,
            holding("caf\u{e9}", "s", '\u{e9}'),
        ),
        ("9", Casing::Snake, malformed("9", "s")),
        ("a b", Casing::Kebab, malformed("a-b", "s")),
        ("a.b.c.d", Casing::Snake, long("a_b_c_d", "s", 6)),
        ("fn", Casing::Snake, reserved("fn", "s")),
        ("Helper", Casing::Snake, reserved("helper", "s")),
        ("a_b", Casing::Snake, taken("a_b", "a.b", "s")),
    ] {
        assert_eq!(scope.reported(text, casing, "s").unwrap_err(), refused);
        assert_eq!(scope.taken, before.taken, "{text:?}");
    }
    // Each name that was refused is free still, and so is the room for it.
    let mut scope = scope.bounded(2, Scope::LENGTH);
    assert_eq!(
        scope
            .reported("a.b.c.d", Casing::Snake, "t")
            .unwrap()
            .name(),
        "a_b_c_d"
    );
    assert_eq!(
        scope.reported("x", Casing::Snake, "u").unwrap_err(),
        full("u", 2)
    );
    assert_eq!(scope.taken.len(), 2);
}

#[test]
fn both_calls_share_the_names_of_one_scope() {
    let mut scope = members();
    scope.reported("id", Casing::Snake, "reported").unwrap();
    let second = scope.numbered("id", Casing::Snake, "numbered").unwrap();
    assert_eq!(second.name(), "id_2");
    assert_eq!(second.first(), Some("reported"));
    assert_eq!(
        scope.reported("id_2", Casing::Snake, "again").unwrap_err(),
        taken("id_2", "numbered", "again")
    );
}

#[test]
fn a_scope_holds_as_many_names_as_it_is_bounded_to() {
    let mut scope = members().bounded(2, Scope::LENGTH);
    assert_eq!(number(&mut scope, "a", Casing::Snake), "a");
    scope.reported("b", Casing::Snake, "B").unwrap();
    assert_eq!(
        scope.numbered("c", Casing::Snake, "C").unwrap_err(),
        full("C", 2)
    );
    assert_eq!(
        scope.reported("d", Casing::Snake, "D").unwrap_err(),
        full("D", 2)
    );
    // A name of nothing is empty before the scope is full.
    assert_eq!(
        scope.reported("", Casing::Snake, "E").unwrap_err(),
        empty("E")
    );

    let mut none = members().bounded(0, Scope::LENGTH);
    assert_eq!(
        none.numbered("a", Casing::Snake, "A").unwrap_err(),
        full("A", 0)
    );
    assert_eq!(
        none.reported("a", Casing::Snake, "A").unwrap_err(),
        full("A", 0)
    );
}

#[test]
fn a_scope_holds_a_thousand_and_twenty_four_names_unasked() {
    assert_eq!(Scope::NAMES, 1024);
    let mut scope = members();
    for at in 0..Scope::NAMES {
        scope
            .reported(&format!("n{at}"), Casing::Snake, "n")
            .unwrap();
    }
    assert_eq!(
        scope
            .reported("one_more", Casing::Snake, "last")
            .unwrap_err(),
        full("last", 1024)
    );
    assert_eq!(
        scope
            .numbered("one_more", Casing::Snake, "last")
            .unwrap_err(),
        full("last", 1024)
    );
}

#[test]
fn a_name_is_as_long_as_the_scope_is_bounded_to() {
    let mut scope = members().bounded(Scope::NAMES, 4);
    scope.reported("abc", Casing::Snake, "under").unwrap();
    scope.reported("abcd", Casing::Snake, "at").unwrap();
    assert_eq!(
        scope.reported("abcde", Casing::Snake, "over").unwrap_err(),
        long("abcde", "over", 4)
    );
    assert_eq!(number(&mut scope, "xyz", Casing::Snake), "xyz");
    assert_eq!(number(&mut scope, "wxyz", Casing::Snake), "wxyz");
    assert_eq!(
        scope.numbered("vwxyz", Casing::Snake, "over").unwrap_err(),
        long("vwxyz", "over", 4)
    );
}

#[test]
fn a_name_is_two_hundred_and_fifty_five_bytes_unasked() {
    assert_eq!(Scope::LENGTH, 255);
    let mut scope = members();
    let at = "a".repeat(255);
    let over = "a".repeat(256);
    scope.reported(&at, Casing::Snake, "at").unwrap();
    assert_eq!(
        scope.reported(&over, Casing::Snake, "over").unwrap_err(),
        long(&over, "over", 255)
    );
    let at = "b".repeat(255);
    let over = "b".repeat(256);
    assert_eq!(number(&mut scope, &at, Casing::Snake), at);
    assert_eq!(
        scope.numbered(&over, Casing::Snake, "over").unwrap_err(),
        long(&over, "over", 255)
    );
}

#[test]
fn the_length_bound_is_of_the_name_as_it_is_written() {
    // The name fits and its number does not, and neither does a keyword
    // written raw.
    let mut scope = members().bounded(Scope::NAMES, 4);
    assert_eq!(number(&mut scope, "abcd", Casing::Snake), "abcd");
    assert_eq!(
        scope.numbered("abcd", Casing::Snake, "again").unwrap_err(),
        long("abcd_2", "again", 4)
    );
    assert_eq!(
        scope.numbered("type", Casing::Snake, "Type").unwrap_err(),
        long("r#type", "Type", 4)
    );
    // Neither took a name: the scope holds the one it had.
    assert_eq!(
        scope.reported("abcd", Casing::Snake, "third").unwrap_err(),
        taken("abcd", "abcd", "third")
    );
    // With room for them, the same names are the first free ones still.
    let mut scope = scope.bounded(Scope::NAMES, 6);
    assert_eq!(number(&mut scope, "abcd", Casing::Snake), "abcd_2");
    assert_eq!(number(&mut scope, "type", Casing::Snake), "r#type");
}

#[test]
fn bounds_asked_for_later_keep_the_names_there_are() {
    let mut scope = members();
    scope
        .reported("a_long_name", Casing::Snake, "first")
        .unwrap();
    scope.reported("other", Casing::Snake, "second").unwrap();
    let mut scope = scope.bounded(1, 3);
    assert_eq!(
        scope
            .reported("a_long_name", Casing::Snake, "third")
            .unwrap_err(),
        long("a_long_name", "third", 3)
    );
    assert_eq!(
        scope.reported("abc", Casing::Snake, "fourth").unwrap_err(),
        full("fourth", 1)
    );
}

#[test]
fn what_is_wrong_with_a_name_is_the_first_fault_in_the_order_they_are_listed() {
    // Malformed before long.
    let mut scope = members().bounded(Scope::NAMES, 2);
    assert_eq!(
        scope.reported("9ab", Casing::Snake, "s").unwrap_err(),
        malformed("9ab", "s")
    );
    assert_eq!(
        scope.reported("a-b", Casing::Kebab, "s").unwrap_err(),
        malformed("a-b", "s")
    );
    // Empty before malformed.
    assert_eq!(
        scope.reported("-", Casing::Kebab, "s").unwrap_err(),
        empty("s")
    );
    // What a name would lose before empty, and before any other.
    assert_eq!(
        scope.reported("\u{e9}", Casing::Kebab, "s").unwrap_err(),
        holding("\u{e9}", "s", '\u{e9}')
    );
    assert_eq!(
        scope.reported("9 \u{e9}", Casing::Snake, "s").unwrap_err(),
        holding("9 \u{e9}", "s", '\u{e9}')
    );
    // Long before reserved.
    assert_eq!(
        scope.reported("type", Casing::Snake, "s").unwrap_err(),
        long("type", "s", 2)
    );
    assert_eq!(
        scope.reported("fn", Casing::Snake, "s").unwrap_err(),
        reserved("fn", "s")
    );
    // Reserved before taken: a name taken before the caller kept it.
    let mut scope = members();
    scope.reported("helper", Casing::Snake, "first").unwrap();
    let mut scope = scope.keeping(&["helper"]);
    assert_eq!(
        scope
            .reported("helper", Casing::Snake, "second")
            .unwrap_err(),
        reserved("helper", "second")
    );
    // Taken before full.
    let mut scope = members().bounded(1, Scope::LENGTH);
    scope.reported("a", Casing::Snake, "first").unwrap();
    assert_eq!(
        scope.reported("a", Casing::Snake, "second").unwrap_err(),
        taken("a", "first", "second")
    );
    // Malformed before full where a name is numbered, and full before long.
    let mut scope = members().bounded(0, 1);
    assert_eq!(
        scope.numbered("a-b", Casing::Snake, "s").unwrap_err(),
        malformed("a-b", "s")
    );
    assert_eq!(
        scope.numbered("ab", Casing::Kebab, "s").unwrap_err(),
        malformed("ab", "s")
    );
    assert_eq!(
        scope.numbered("ab", Casing::Snake, "s").unwrap_err(),
        full("s", 0)
    );
}

#[test]
fn a_generators_own_names_are_taken_within_no_bound() {
    let mut scope = members().bounded(0, 0);
    assert_eq!(scope.take("field", Casing::Snake, "+").name(), "field");
    let second = scope.take("field", Casing::Snake, "-");
    assert_eq!(second.name(), "field_2");
    assert_eq!(second.wanted(), Some("field"));
    assert_eq!(second.first(), Some("+"));
}

#[test]
fn each_refusal_has_a_kind_and_says_what_it_is() {
    let cases = [
        (empty("--"), "empty", "`--` gives no name"),
        (
            taken("user_id", "user-id", "userId"),
            "taken",
            "`user_id` names both `user-id` and `userId`",
        ),
        (
            reserved("type", "Type"),
            "reserved",
            "`type`, which names `Type`, is a word that is kept",
        ),
        (
            malformed("a-b", "a b"),
            "malformed",
            "`a-b`, which names `a b`, is no name",
        ),
        (
            holding("caf\u{e9}", "menu", '\u{e9}'),
            "malformed",
            "`caf\u{e9}`, which names `menu`, holds `\u{e9}` (U+00E9), which no name can hold",
        ),
        (
            holding("a\u{1d400}", "bold", '\u{1d400}'),
            "malformed",
            "`a\u{1d400}`, which names `bold`, holds `\u{1d400}` (U+1D400), which no name can hold",
        ),
        (
            long("abcde", "a b c d e", 4),
            "long",
            "the name of `a b c d e` is longer than 4 bytes",
        ),
        (
            full("last", 2),
            "full",
            "`last` is one name more than the 2 a scope holds",
        ),
    ];
    for (unnamed, kind, said) in cases {
        assert_eq!(unnamed.kind(), kind);
        assert_eq!(unnamed.to_string(), said);
    }
}

#[test]
fn each_refusal_says_the_source_it_refuses_and_what_it_knows_beside() {
    let cases = [
        (empty("--"), None, "--", None, None),
        (
            taken("user_id", "user-id", "userId"),
            Some("user_id"),
            "userId",
            Some("user-id"),
            None,
        ),
        (reserved("type", "Type"), Some("type"), "Type", None, None),
        (malformed("a-b", "a b"), Some("a-b"), "a b", None, None),
        (
            long("abcde", "a b c d e", 4),
            Some("abcde"),
            "a b c d e",
            None,
            Some(4),
        ),
        (full("last", 2), None, "last", None, Some(2)),
    ];
    for (unnamed, name, refused, first, most) in cases {
        assert_eq!(unnamed.name(), name, "{unnamed}");
        assert_eq!(unnamed.refused(), refused, "{unnamed}");
        assert_eq!(unnamed.first(), first, "{unnamed}");
        assert_eq!(unnamed.most(), most, "{unnamed}");
        assert_eq!(unnamed.held(), None, "{unnamed}");
    }
    let held = holding("caf\u{e9}", "menu", '\u{e9}');
    assert_eq!(held.held(), Some('\u{e9}'));
    assert_eq!(held.name(), Some("caf\u{e9}"));
    assert_eq!(held.refused(), "menu");
    assert_eq!((held.first(), held.most()), (None, None));
}
