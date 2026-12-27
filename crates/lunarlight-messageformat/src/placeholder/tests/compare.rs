//! What `compare` finds between a source and its translation.

use super::*;

/// What `compare` finds, each as its kind, what it refers to and the text
/// of its place in the message it is in.
fn mismatches(style: Style, source: &str, translation: &str) -> Vec<String> {
    let asked = style.find(source).unwrap();
    let given = style.find(translation).unwrap();
    style
        .compare(&asked, &given)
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
    // A size that says nothing of its conversion is no other conversion.
    assert_eq!(
        mismatches(Style::Printf, "%p %C %S", "%lp %lC %hS"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::Printf, "%s", "%ls"),
        ["other_conversion Positional(1) %ls"]
    );
    // A star's argument is one of its own, which a translation may place.
    assert_eq!(
        mismatches(Style::Printf, "%*d %s", "%3$s %2$*1$d"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::Printf, "%.*f", "%2$.*1$f"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(Style::Printf, "%*d", "%d"),
        ["missing Positional(2) %*d"]
    );
    assert_eq!(
        mismatches(Style::Printf, "%*d", "%d %d"),
        Vec::<String>::new()
    );
    assert_eq!(
        mismatches(
            Style::Mf2,
            ".local $x = {$count :number} {{{$x}}}",
            "{$count :number}"
        ),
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

#[test]
fn a_laravel_key_is_one_with_text_of_another_script_written_against_it() {
    for (source, translation) in [
        (":n", ":n"),
        ("Took :nmin", "Заняло :nм"),
        ("Заняло :nм", "Took :nmin"),
        (":durationms", ":durationмс"),
        (":seconds seconds", ":secondsс"),
        (":secondsс", ":seconds seconds"),
        (":nм", ":nс"),
        (":Days", ":DAYSс"),
        (":name", ":Nameс"),
        (":n_1", ":n_1м"),
        // The longest key a name begins with is its key.
        (":nmin of :n", ":nmм из :nм"),
        (":имя", ":Имя"),
        (":é", ":é"),
    ] {
        assert_eq!(
            mismatches(Style::Laravel, source, translation),
            Vec::<String>::new(),
            "{source} {translation}"
        );
    }
}

#[test]
fn a_laravel_name_in_ascii_alone_is_no_key_cut_short() {
    let found = |source, translation| mismatches(Style::Laravel, source, translation);
    assert_eq!(
        found(":n", ":m"),
        ["missing Named(\"n\") :n", "unknown Named(\"m\") :m"]
    );
    assert_eq!(
        found(":name", ":n"),
        ["missing Named(\"name\") :name", "unknown Named(\"n\") :n"]
    );
    assert_eq!(
        found(":n", ":nmin"),
        ["missing Named(\"n\") :n", "unknown Named(\"nmin\") :nmin"]
    );
    assert_eq!(
        found(":nmin", ":mм"),
        ["missing Named(\"nmin\") :nmin", "unknown Named(\"m\") :mм"]
    );
    // A key the translation leaves out is missing, whatever it begins with.
    assert_eq!(
        found(":count of :n", ":nм и :nм"),
        [
            "missing Named(\"count\") :count",
            "other_count Named(\"n\") :nм"
        ]
    );
    assert_eq!(found(":n", ":nм и :nм"), ["other_count Named(\"n\") :nм"]);
    assert_eq!(found(":n", ":n :xм"), ["unknown Named(\"x\") :xм"]);
    // The capitals of a key are told from those of its first letter.
    assert_eq!(
        found(":name", ":NaMEс"),
        [
            "missing Named(\"name\") :name",
            "unknown Named(\"naME\") :NaMEс"
        ]
    );
    assert_eq!(
        found(":name", ":nAMEс"),
        [
            "missing Named(\"name\") :name",
            "unknown Named(\"nAME\") :nAMEс"
        ]
    );
    // A name of another script alone is its own key.
    assert_eq!(
        found(":имя", ":город"),
        [
            "missing Named(\"имя\") :имя",
            "unknown Named(\"город\") :город"
        ]
    );
    // What passes unfound: a key cut short with such text against it.
    assert_eq!(found(":name", ":nм"), Vec::<String>::new());
}

#[test]
fn every_other_syntax_is_compared_by_its_names_whole() {
    let asked = mustache("{{n}}").unwrap();
    let given = mustache("{{nм}}").unwrap();
    assert_eq!(compare(&asked, &given).len(), 2);
    for style in Style::ALL {
        let found = style.compare(&asked, &given).len();
        assert_eq!(
            found,
            if style == Style::Laravel { 0 } else { 2 },
            "{style:?}"
        );
    }
    // What is no name is compared as it is.
    let asked = printf("%s :nм").unwrap();
    assert_eq!(compare_laravel(&asked, &[]), compare(&asked, &[]));
    assert_eq!(compare_laravel(&asked, &asked), Vec::new());
}

/// What `compare_laravel_with` finds between two messages of an application
/// that passes `keys`, as `mismatches` writes it. Both ways of reading the
/// messages say the same.
fn known(keys: &[&str], source: &str, translation: &str) -> Vec<String> {
    let find = |asked: &[Placeholder], given: &[Placeholder]| -> Vec<String> {
        compare_laravel_with(asked, given, keys)
            .iter()
            .map(|mismatch| format!("{} {:?}", mismatch.kind.name(), mismatch.placeholder))
            .collect()
    };
    let read = |text: &str| laravel(text).unwrap();
    let read_with = |text: &str| laravel_with(text, keys).unwrap();
    let found = find(&read(source), &read(translation));
    let found_with = find(&read_with(source), &read_with(translation));
    assert_eq!(found, found_with, "{source} {translation}");
    found
}

#[test]
fn a_laravel_placeholder_is_the_longest_key_it_begins_with() {
    for (keys, source, translation) in [
        (&["n"][..], ":nm", ":nmin"),
        (&["n"][..], ":nh", ":nt"),
        (&["n"][..], ":n", ":Nmin"),
        (&["seconds"][..], ":secondss", ":SECONDSs"),
        (&["seconds"][..], ":Secondsx", ":secondsс"),
        // A key that begins with another is its own, in either order.
        (&["n", "name"][..], ":names of :nm", ":nmin of :namen"),
        (&["name", "n"][..], ":names of :nm", ":nmin of :namen"),
        // A key neither message has changes nothing, and nor does an empty one.
        (&["other", ""][..], ":name", ":name"),
        (&["имя"][..], ":имяx", ":Имяy"),
    ] {
        assert_eq!(
            known(keys, source, translation),
            Vec::<String>::new(),
            "{keys:?} {source} {translation}"
        );
    }
}

#[test]
fn a_laravel_key_that_is_missing_is_found_whatever_is_passed() {
    let cut = ["missing Named(\"name\")", "unknown Named(\"n\")"];
    assert_eq!(known(&["name"], ":name", ":n"), cut);
    assert_eq!(known(&["n", "name"], ":name", ":nom"), cut);
    // Its text of another script hides it no more once it is known.
    assert_eq!(known(&[], ":name", ":nм"), Vec::<String>::new());
    assert_eq!(known(&["name"], ":name", ":nм"), cut);
    // One that is not known is compared by its name.
    assert_eq!(
        known(&["n"], ":count", ":cout"),
        ["missing Named(\"count\")", "unknown Named(\"cout\")"]
    );
    assert_eq!(
        known(&["n"], ":n :n", ":nmin"),
        ["other_count Named(\"n\")"]
    );
    // A key passed in capitals is none written small.
    assert_eq!(
        known(&["N"], ":N", ":n"),
        ["missing Named(\"N\")", "unknown Named(\"n\")"]
    );
    // What passes unfound: a key that is not known and begins with one that is.
    assert_eq!(known(&["n"], ":name", ":nom"), Vec::<String>::new());
}

#[test]
fn a_laravel_key_that_is_passed_is_found_after_any_colon() {
    let found = |keys: &[&str], text: &str| -> Vec<String> {
        laravel_with(text, keys)
            .unwrap()
            .iter()
            .map(|one| format!("{} {:?} {}", &text[one.span.clone()], one.kind, one.format))
            .collect()
    };
    assert_eq!(
        found(&["n"], ":nmin :Nmin :other"),
        [
            ":n Named(\"n\") ",
            ":N Named(\"n\") upper",
            ":other Named(\"other\") "
        ]
    );
    assert_eq!(
        found(&["name"], ":Names :NAMES :nAME"),
        [
            ":Name Named(\"name\") first",
            ":NAME Named(\"name\") upper",
            ":nAME Named(\"nAME\") "
        ]
    );
    // Where prose has none: after a letter, a digit or another colon.
    assert_eq!(
        found(&["n", "0", "first-name"], "a:n 1:0 ::n :first-name: done"),
        [
            ":n Named(\"n\") ",
            ":0 Named(\"0\") ",
            ":n Named(\"n\") ",
            ":first-name Named(\"first-name\") "
        ]
    );
    // A key that holds a colon is read past it.
    assert_eq!(found(&["a:b", "b"], ":a:b"), [":a:b Named(\"a:b\") "]);
    // An empty key replaces a lone colon, which is no placeholder.
    assert_eq!(found(&[""], "Note: :a"), [":a Named(\"a\") "]);
    // Of two keys with a form alike, the later has it, as in Laravel's array.
    assert_eq!(found(&["n", "N"], ":N"), [":N Named(\"N\") "]);
    assert_eq!(found(&["N", "n"], ":N"), [":N Named(\"n\") upper"]);
    let long = "x".repeat(MOST_BYTES + 1);
    assert_eq!(laravel_with(&long, &["n"]).unwrap_err().kind(), "too_long");
}
