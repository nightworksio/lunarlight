use super::super::examples::{self, backslash, html, piped, plain, shown};
use super::super::{Escape, Fences, Heading, Links};
use super::*;

/// A text with every block and mark a profile's marks are written for.
const EVERY_MARK: &str =
    "# Head\n\n*a* **b** ~~c~~\n\n- one\n- [x] done\n- [ ] to do\n\n---\n\n```\nx\n```";

#[test]
fn each_fault_is_named_once_and_told() {
    let names: Vec<&str> = ProfileError::ALL.iter().map(|fault| fault.kind()).collect();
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
    let told: Vec<String> = ProfileError::ALL.iter().map(ToString::to_string).collect();
    for (fault, sentence) in ProfileError::ALL.iter().zip(&told) {
        assert!(sentence.starts_with("the profile"), "{fault:?}");
    }
    let mut unique = told.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), told.len());
    let error: &dyn std::error::Error = &ProfileError::Rule;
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
    assert_eq!(held(piped(), backslash()), Err(ProfileError::Escape));
    assert_eq!(
        held(Profile::new(Escape::Backslash, Links::Shown), backslash()),
        Err(ProfileError::Links)
    );
    assert_eq!(
        held(shown().targets_as_written(), shown()),
        Err(ProfileError::TargetsAsWritten)
    );
    assert_eq!(
        held(shown(), shown().targets_as_written()),
        Err(ProfileError::TargetsAsWritten)
    );
    assert_eq!(held(plain().html(), plain()), Err(ProfileError::Html));
    assert_eq!(held(plain().mentions(&[]), html()), Err(ProfileError::Html));
    assert_eq!(
        held(backslash().sigils(&['@']), backslash()),
        Err(ProfileError::Sigils)
    );
    assert_eq!(
        held(html().mentions(&[]), html()),
        Err(ProfileError::Mentions)
    );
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
        assert_eq!(
            shown().fences(fences).held_to(&shown()),
            Err(ProfileError::Fences)
        );
        assert_eq!(
            plain().fences(fences).held_to(&plain()),
            Err(ProfileError::Fences)
        );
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
    assert_eq!(bare.heading(Heading::Hashes(0)).held_to(&own), Ok(()));
    assert_eq!(
        bare.heading(Heading::Hashes(1)).held_to(&own),
        Err(ProfileError::Heading)
    );
    for mark in [
        "", "***", "~~~", "*_", "_*", "``", "`", "<", "@", "a", "*a", "\\*",
    ] {
        let held = |profile: Profile| profile.held_to(&own);
        assert_eq!(
            held(own.heading(Heading::Wrapped(mark))),
            Err(ProfileError::Heading),
            "{mark}"
        );
        assert_eq!(
            held(own.emphasis(mark)),
            Err(ProfileError::Emphasis),
            "{mark}"
        );
        assert_eq!(held(own.strong(mark)), Err(ProfileError::Strong), "{mark}");
        assert_eq!(held(own.strike(mark)), Err(ProfileError::Strike), "{mark}");
    }
    // A mark that is a sigil a profile breaks is not held.
    let starred = own.sigils(&['@', '\u{FF20}', '\u{FE6B}', '#', '*']);
    assert_eq!(starred.held_to(&own), Ok(()));
    assert_eq!(
        starred.emphasis("*").held_to(&own),
        Err(ProfileError::Emphasis)
    );
    assert_eq!(starred.emphasis("_").held_to(&own), Ok(()));
}

/// Bullets, task marks and rules that are held, though not the own.
const HELD_MARKS: [&str; 40] = [
    "",
    " ",
    "- ",
    "* ",
    "+ ",
    "_",
    "* * *",
    "----",
    "___",
    "=",
    "===",
    ". ",
    ",",
    ";",
    "?",
    "^",
    "%",
    "\u{2248}",
    "\u{2248}\u{2248}\u{2248}",
    "\u{00A7}",
    "\u{00BB} ",
    "\u{00D7}",
    "\u{2261}",
    "\u{2022} ",
    "\u{25E6} ",
    "\u{2705}",
    "\u{2B1C}",
    "\u{2714}\u{FE0F}",
    "\u{2500}\u{2500}\u{2500}",
    "\u{00B7}",
    "\u{2014}",
    "\u{2192} ",
    "\u{2023}",
    "\u{2B50}",
    "\u{1F1F3}\u{1F1F1}",
    "\u{1F468}\u{200D}\u{1F4BB}",
    "\u{1F44D}\u{1F3FD}",
    "\u{2611}\u{FE0E}",
    "\u{1F201}",
    "\u{1FA77}",
];

/// Bullets, task marks and rules that are not held.
const REFUSED_MARKS: [&str; 77] = [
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
    "|",
    "x",
    "$",
    "/",
    "//",
    "\"",
    "'",
    "{",
    "}",
    ">",
    "=x",
    ".1",
    // The operators that are an ASCII mark with a stroke through it.
    "\u{2260}",
    "\u{226E}",
    "\u{226F}",
    // A sign that folds into a space and a mark, and a letter among them.
    "\u{00A8}",
    "\u{00B5}",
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
    // Letters outside ASCII, which a target may read in a name.
    "\u{00E9}",
    "\u{0430}",
    // Hangul fillers, which show as nothing.
    "\u{115F}",
    "\u{1160}",
    "\u{3164}",
    "\u{FFA0}",
    // Format characters: unseen, or attached to the text that follows.
    "\u{034F}",
    "\u{180B}",
    "\u{FFF9}",
    "\u{1D173}",
    "\u{13430}",
    "\u{1BCA0}",
    "\u{E0001}",
    "\u{0600}",
    "\u{06DD}",
    "\u{070F}",
    "\u{08E2}",
    "\u{110BD}",
    // Forms that fold into ASCII: vertical, small, sub- and
    // superscript, enclosed and parenthesised.
    "\u{FE13}",
    "\u{FE35}",
    "\u{FE47}",
    "\u{207D}",
    "\u{208E}",
    "\u{2474}",
    "\u{24D0}",
    "\u{2024}",
    "\u{1F100}",
    "\u{1F110}",
    "\u{1FBF0}",
];

#[test]
fn a_bullet_a_task_s_marks_and_a_rule_are_plain() {
    let own = backslash();
    for mark in HELD_MARKS {
        let profile = own.bullet(mark).tasks(mark, mark).rule(mark);
        assert_eq!(profile.held_to(&own), Ok(()), "{mark:?}");
    }
    for mark in REFUSED_MARKS {
        assert_eq!(
            own.bullet(mark).held_to(&own),
            Err(ProfileError::Bullet),
            "{mark:?}"
        );
        assert_eq!(
            own.tasks(mark, "\u{2B1C}").held_to(&own),
            Err(ProfileError::Tasks),
            "{mark:?}"
        );
        assert_eq!(
            own.tasks("\u{2705}", mark).held_to(&own),
            Err(ProfileError::Tasks),
            "{mark:?}"
        );
        assert_eq!(
            own.rule(mark).held_to(&own),
            Err(ProfileError::Rule),
            "{mark:?}"
        );
    }
    // A character a profile breaks as a sigil is no plain one there.
    let dotted = own.sigils(&['@', '\u{FF20}', '\u{FE6B}', '#', '\u{2022}']);
    assert_eq!(dotted.held_to(&own), Ok(()));
    assert_eq!(
        dotted.bullet("\u{2022} ").held_to(&own),
        Err(ProfileError::Bullet)
    );
    assert_eq!(
        own.bullet("\u{2022} ").held_to(&dotted),
        Err(ProfileError::Sigils)
    );
    // The other's own bullet is held, whatever it is made of.
    assert_eq!(piped().bullet("\u{2022} ").held_to(&piped()), Ok(()));
}

#[test]
fn the_ascii_a_mark_may_hold_is_a_space_and_eleven_marks() {
    let own = backslash();
    let held: String = (0..=0x7F_u8)
        .map(char::from)
        .filter(|character| {
            let mark = character.to_string();
            own.rule(&mark).held_to(&own) == Ok(())
        })
        .collect();
    assert_eq!(held, " %*+,-.;=?^_");
}

/// The first and the last character of each run of symbols a mark may
/// hold, and the characters straight before and after it where they are
/// not held.
type Run = (char, char, &'static [char]);

const RUNS: [Run; 10] = [
    ('\u{00A7}', '\u{00A7}', &['\u{00A6}', '\u{00A8}']),
    ('\u{00AB}', '\u{00AC}', &['\u{00AA}', '\u{00AD}']),
    ('\u{00B0}', '\u{00B1}', &['\u{00AF}', '\u{00B2}']),
    ('\u{00B6}', '\u{00B7}', &['\u{00B5}', '\u{00B8}']),
    ('\u{00BB}', '\u{00BB}', &['\u{00BA}', '\u{00BC}']),
    ('\u{00D7}', '\u{00D7}', &['\u{00D6}', '\u{00D8}']),
    ('\u{00F7}', '\u{00F7}', &['\u{00F6}', '\u{00F8}']),
    // The arrows end where the operators begin.
    ('\u{2200}', '\u{225F}', &['\u{2260}']),
    ('\u{2261}', '\u{226D}', &['\u{2260}', '\u{226E}']),
    ('\u{2270}', '\u{22FF}', &['\u{226F}', '\u{2300}']),
];

#[test]
fn a_run_of_signs_is_held_from_its_first_to_its_last_and_no_further() {
    let own = backslash();
    let held = |character: char| own.rule(&character.to_string()).held_to(&own);
    for (first, last, outside) in RUNS {
        assert_eq!(held(first), Ok(()), "{first:?}");
        assert_eq!(held(last), Ok(()), "{last:?}");
        for character in outside {
            assert_eq!(held(*character), Err(ProfileError::Rule), "{character:?}");
        }
    }
    // The arrows before the operators are held as the operators are.
    assert_eq!(held('\u{21FF}'), Ok(()));
}

#[test]
fn a_held_profile_writes_inert_messages() {
    let marks = [
        ("*", "- ", "\u{2705}", "* * *"),
        ("__", "+ ", "\u{2B1C}", "___"),
        ("~~", "\u{2022} ", "", "----"),
        ("_", ". ", "=", "==="),
        ("*", "\u{00BB} ", "\u{2248}", "\u{2248}\u{2248}\u{2248}"),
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
                super::super::judged::check(&message, &own),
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
            super::super::judged::check(&message, &own).is_err(),
            "{profile:?}"
        );
    }
}

#[test]
fn a_heading_of_hashes_holds_where_the_other_writes_them_as_deep() {
    for own in examples::all() {
        let deepest = match own.heading {
            Heading::Hashes(most) => most,
            Heading::Bare | Heading::Wrapped(_) => 0,
        };
        for most in 0..=u8::MAX {
            let profile = own.heading(Heading::Hashes(most));
            let held = profile.held_to(&own);
            if most > deepest {
                assert_eq!(held, Err(ProfileError::Heading), "{own:?} {most}");
                continue;
            }
            assert_eq!(held, Ok(()), "{own:?} {most}");
            for markdown in ["###### tag", "# @everyone", "## #general", "#"] {
                let message = profile.convert(markdown).unwrap();
                assert_eq!(
                    super::super::judged::check(&message, &own),
                    Ok(()),
                    "{own:?} {most} {markdown}"
                );
            }
        }
    }
    // A heading of hashes on a target that reads none would show a `#`
    // the target may read as a tag.
    let message = plain()
        .heading(Heading::Hashes(1))
        .convert("# tag")
        .unwrap();
    assert!(super::super::judged::check(&message, &plain()).is_err());
    // A bare heading, and one wrapped in a mark held, hold where the
    // other writes hashes.
    assert_eq!(
        backslash().heading(Heading::Bare).held_to(&backslash()),
        Ok(())
    );
    let wrapped = backslash().heading(Heading::Wrapped("**"));
    assert_eq!(wrapped.held_to(&backslash()), Ok(()));
    assert_eq!(
        backslash()
            .heading(Heading::Wrapped("<"))
            .held_to(&backslash()),
        Err(ProfileError::Heading)
    );
}
