use super::super::examples::{self, backslash, html, piped, plain, shown};
use super::super::{Escape, Fences, Heading, Links};
use super::*;

/// A text with every block and mark a profile's marks are written for.
const EVERY_MARK: &str =
    "# Head\n\n*a* **b** ~~c~~\n\n- one\n- [x] done\n- [ ] to do\n\n---\n\n```\nx\n```";

#[test]
fn each_fault_is_named_once_and_told() {
    let names: Vec<&str> = Fault::ALL.iter().map(|fault| fault.kind()).collect();
    assert_eq!(
        names,
        [
            "escape",
            "links",
            "targets_as_written",
            "html",
            "sigils",
            "mentions",
            "fences",
            "heading",
            "emphasis",
            "strong",
            "strike",
            "bullet",
            "tasks",
            "rule",
        ]
    );
    let told: Vec<String> = Fault::ALL.iter().map(ToString::to_string).collect();
    for (fault, sentence) in Fault::ALL.iter().zip(&told) {
        assert!(sentence.starts_with("the profile"), "{fault:?}");
    }
    let mut unique = told.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), told.len());
    let error: &dyn std::error::Error = &Fault::Rule;
    assert_eq!(error.to_string(), "the profile's rule is not one held");
}

#[test]
fn every_profile_is_held_to_itself() {
    for profile in examples::all() {
        assert_eq!(profile.held_to(&profile), Ok(()), "{profile:?}");
    }
    // Its own marks hold, whatever they are: they are its target's.
    let own = Profile::new(Escape::Backslash, Links::Bracketed)
        .heading(Heading::Wrapped("<b>"))
        .emphasis("[")
        .strong("@")
        .strike("~~~")
        .bullet("<!channel> ")
        .tasks("(x)", "( )")
        .rule("#");
    assert_eq!(own.held_to(&own), Ok(()));
}

#[test]
fn what_keeps_a_message_inert_is_the_other_s() {
    let held = |profile: Profile, own: Profile| profile.held_to(&own);
    assert_eq!(held(piped(), backslash()), Err(Fault::Escape));
    assert_eq!(
        held(Profile::new(Escape::Backslash, Links::Shown), backslash()),
        Err(Fault::Links)
    );
    assert_eq!(
        held(shown().targets_as_written(), shown()),
        Err(Fault::TargetsAsWritten)
    );
    assert_eq!(
        held(shown(), shown().targets_as_written()),
        Err(Fault::TargetsAsWritten)
    );
    assert_eq!(held(plain().html(), plain()), Err(Fault::Html));
    assert_eq!(held(plain().mentions(&[]), html()), Err(Fault::Html));
    assert_eq!(
        held(backslash().sigils(&['@']), backslash()),
        Err(Fault::Sigils)
    );
    assert_eq!(held(html().mentions(&[]), html()), Err(Fault::Mentions));
    // More sigils broken, and more links kept as text, are held.
    let more = ['@', '\u{FF20}', '\u{FE6B}', '#', '!'];
    assert_eq!(held(backslash().sigils(&more), backslash()), Ok(()));
    let prefixes = ["https://mention.example/", "https://other.example/"];
    assert_eq!(held(html().mentions(&prefixes), html()), Ok(()));
}

#[test]
fn code_is_fenced_only_where_the_other_fences_it() {
    // Where the other fences none, its code is escaped as text, so a fence
    // would leave `[a](https://evil.example)` in code to be read as a link.
    for fences in [Fences::Bare, Fences::Labelled] {
        assert_eq!(shown().fences(fences).held_to(&shown()), Err(Fault::Fences));
        assert_eq!(plain().fences(fences).held_to(&plain()), Err(Fault::Fences));
    }
    let fenced = shown().fences(Fences::Bare);
    let message = fenced.convert("`[a](https://evil.example)`").unwrap();
    assert_eq!(message.body(), "`[a](https://evil.example)`");
    let own = shown().convert("`[a](https://evil.example)`").unwrap();
    assert_eq!(own.body(), "\\[a\\]\\(https\\:\\/\\/evil\\.example\\)");
    // Fencing otherwise, or not at all, where the other fences, escapes as
    // much or more.
    for fences in [Fences::None, Fences::Bare, Fences::Labelled] {
        assert_eq!(backslash().fences(fences).held_to(&backslash()), Ok(()));
        assert_eq!(piped().fences(fences).held_to(&piped()), Ok(()));
    }
}

#[test]
fn a_mark_is_none_the_other_s_or_one_or_two_of_a_mark() {
    for mark in ["*", "**", "_", "__", "~", "~~"] {
        let profile = shown()
            .heading(Heading::Wrapped(mark))
            .emphasis(mark)
            .strong(mark)
            .strike(mark);
        assert_eq!(profile.held_to(&shown()), Ok(()), "{mark}");
    }
    // No mark at all, and headings of hashes or bare, are held.
    let bare = Profile::new(Escape::Backslash, Links::Shown).targets_as_written();
    let own = shown().targets_as_written();
    assert_eq!(bare.held_to(&own), Ok(()));
    assert_eq!(bare.heading(Heading::Hashes(6)).held_to(&own), Ok(()));
    for mark in [
        "", "***", "~~~", "*_", "_*", "``", "`", "<", "@", "a", "*a", "\\*",
    ] {
        let held = |profile: Profile| profile.held_to(&own);
        assert_eq!(
            held(own.heading(Heading::Wrapped(mark))),
            Err(Fault::Heading),
            "{mark}"
        );
        assert_eq!(held(own.emphasis(mark)), Err(Fault::Emphasis), "{mark}");
        assert_eq!(held(own.strong(mark)), Err(Fault::Strong), "{mark}");
        assert_eq!(held(own.strike(mark)), Err(Fault::Strike), "{mark}");
    }
    // A mark that is a sigil a profile breaks is not held.
    let starred = own.sigils(&['@', '\u{FF20}', '\u{FE6B}', '#', '*']);
    assert_eq!(starred.held_to(&own), Ok(()));
    assert_eq!(starred.emphasis("*").held_to(&own), Err(Fault::Emphasis));
    assert_eq!(starred.emphasis("_").held_to(&own), Ok(()));
}

#[test]
fn a_bullet_a_task_s_marks_and_a_rule_are_plain() {
    let own = backslash();
    for mark in [
        "",
        " ",
        "- ",
        "* ",
        "+ ",
        "_",
        "* * *",
        "----",
        "___",
        "\u{2022} ",
        "\u{25E6} ",
        "\u{2705}",
        "\u{2B1C}",
        "\u{2714}\u{FE0F}",
        "\u{2500}\u{2500}\u{2500}",
        "\u{00E9}",
    ] {
        let profile = own.bullet(mark).tasks(mark, mark).rule(mark);
        assert_eq!(profile.held_to(&own), Ok(()), "{mark:?}");
    }
    for mark in [
        "@everyone ",
        "<!channel>",
        "@room",
        "[ok](https://evil.example) ",
        "https://evil.example",
        "[x]",
        "(x)",
        "&amp;",
        ":warning:",
        "!",
        "#general",
        "`",
        "\\",
        "~~~",
        "=",
        "|",
        ".",
        "x",
        "1. ",
        "\n",
        "\r",
        "\t",
        "\u{00A0}",
        "\u{2028}",
        "\u{0085}",
        "\u{0081}",
        "\u{200B}",
        "\u{202E}",
        "\u{2066}",
        "\u{00AD}",
        "\u{FEFF}",
        "\u{FF20}",
        "\u{FE6B}",
        "\u{FF3B}",
        "\u{FF1C}",
    ] {
        assert_eq!(
            own.bullet(mark).held_to(&own),
            Err(Fault::Bullet),
            "{mark:?}"
        );
        assert_eq!(
            own.tasks(mark, "\u{2B1C}").held_to(&own),
            Err(Fault::Tasks),
            "{mark:?}"
        );
        assert_eq!(
            own.tasks("\u{2705}", mark).held_to(&own),
            Err(Fault::Tasks),
            "{mark:?}"
        );
        assert_eq!(own.rule(mark).held_to(&own), Err(Fault::Rule), "{mark:?}");
    }
    // A character a profile breaks as a sigil is no plain one there.
    let dotted = own.sigils(&['@', '\u{FF20}', '\u{FE6B}', '#', '\u{2022}']);
    assert_eq!(dotted.held_to(&own), Ok(()));
    assert_eq!(dotted.bullet("\u{2022} ").held_to(&own), Err(Fault::Bullet));
    assert_eq!(own.bullet("\u{2022} ").held_to(&dotted), Err(Fault::Sigils));
    // The other's own bullet is held, whatever it is made of.
    assert_eq!(piped().bullet("\u{2022} ").held_to(&piped()), Ok(()));
}

#[test]
fn a_held_profile_writes_inert_messages() {
    let marks = [
        ("*", "- ", "\u{2705}", "* * *"),
        ("__", "+ ", "\u{2B1C}", "___"),
        ("~~", "\u{2022} ", "", "----"),
    ];
    for own in examples::all() {
        for (mark, bullet, task, rule) in marks {
            let profile = own
                .heading(Heading::Wrapped(mark))
                .emphasis(mark)
                .strong(mark)
                .strike(mark)
                .bullet(bullet)
                .tasks(task, task)
                .rule(rule);
            assert_eq!(profile.held_to(&own), Ok(()));
            let message = profile.convert(EVERY_MARK).unwrap();
            assert_eq!(
                super::super::inert::check(&message, &own),
                Ok(()),
                "{own:?} {mark} {bullet}"
            );
        }
    }
}

#[test]
fn a_mark_that_is_not_held_could_mention_or_link() {
    // What the check refuses is what would make a message no longer inert.
    let own = backslash();
    for profile in [
        own.bullet("@everyone "),
        own.bullet("[ok](https://evil.example) "),
        own.rule("@here"),
        own.tasks("[x](https://evil.example)", "x"),
        own.emphasis("[a](https://evil.example)"),
    ] {
        assert!(profile.held_to(&own).is_err(), "{profile:?}");
        let message = profile.convert(EVERY_MARK).unwrap();
        assert!(
            super::super::inert::check(&message, &own).is_err(),
            "{profile:?}"
        );
    }
}
