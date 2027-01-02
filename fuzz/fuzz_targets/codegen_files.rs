//! `lunarlight_codegen` writes the types of any schema in each language, and
//! any text as a name, a literal and a comment, without stopping the process.
//!
//! The first byte chooses the language and how a literal is written, the
//! second what the generator is asked for, and the rest is a text. Its first
//! line names the document's type, and what follows is the schema, in which
//! `x-secret` marks a secret.
//!
//! What is generated is the same each time. It is refused only in a language
//! no types are written in, for two names that are one where none is
//! numbered, and for a secret where shapes are asked for. Each file has a path of its own in any case, below the
//! directory it is written to; its text ends its last line, has no space at
//! a line's end, and holds no character that hides or turns a text around.
//!
//! The text as a literal is read back as itself by a reader of its own here,
//! so nothing in it ends the literal, and so is a property's name; as a
//! comment it ends no comment, and as a name it is a word the language does
//! not keep.

#![no_main]

use std::collections::BTreeSet;

use libfuzzer_sys::fuzz_target;
use lunarlight_codegen::{
    Casing, File, GenerateError, Generator, Language, Place, Quote, Style, Writer, inert, property,
};
use lunarlight_schema::{Limits, Model, Schema};

/// The keyword that marks a secret.
const SECRET: &str = "x-secret";

/// Whether `character` is a control or a mark that turns a text around or
/// ends a line unseen, which nothing that is written holds.
fn hides(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}'
        )
}

/// What holds of every text that is written: each line is ended, by `\n`
/// alone, with no space before it, and nothing in it hides. A tab is as it is
/// in a comment.
fn shown(text: &str) {
    assert!(text.ends_with('\n'), "{text:?}");
    for line in text.split('\n') {
        assert!(!line.ends_with([' ', '\t']), "{line:?}");
        assert!(
            !line
                .chars()
                .any(|character| character != '\t' && hides(character)),
            "{line:?}"
        );
    }
}

/// The generator of `language` that the bits of `asked` ask for.
fn generator(language: Language, asked: u8, root: &str) -> Generator {
    let steps: [fn(Generator) -> Generator; 8] = [
        Generator::numbered,
        Generator::open,
        Generator::shapes,
        Generator::shapes_with_secrets,
        Generator::defaults,
        Generator::single_option,
        Generator::fields_in_place,
        Generator::live_markdown,
    ];
    steps
        .into_iter()
        .enumerate()
        .filter(|(bit, _)| asked & (1 << bit) != 0)
        .fold(Generator::new(language), |made, (_, step)| step(made))
        .root(root)
        .namespace(root)
}

/// What is generated of `model`, as `asked` says.
fn files(model: &Model, language: Language, asked: u8, root: &str) {
    let generator = generator(language, asked, root);
    let made = generator.files(model);
    assert_eq!(generator.files(model), made);
    let files = match made {
        Ok(files) => files,
        Err(refused) => {
            assert!(!refused.to_string().is_empty());
            match refused {
                GenerateError::Unwritten(unwritten) => {
                    assert_eq!(unwritten, language);
                    assert!(!Generator::LANGUAGES.contains(&language));
                }
                GenerateError::Collided(collided) => {
                    assert!(asked & 1 == 0 && !collided.collisions().is_empty());
                }
                GenerateError::Shown(shown) => {
                    assert!(asked & 0b1100 != 0 && !shown.types().is_empty());
                    assert!(matches!(language, Language::Php | Language::Python));
                }
                other => panic!("{other}"),
            }
            return;
        }
    };
    assert!(!files.is_empty());
    let end = match language {
        Language::Php => ".php",
        Language::Python => ".py",
        Language::Rust => ".rs",
        Language::TypeScript => ".ts",
        other => panic!("{other:?} has files"),
    };
    for file in &files {
        let path = file.path();
        assert!(path.is_ascii() && path.ends_with(end), "{path:?}");
        assert!(
            path.split('/')
                .all(|part| !part.is_empty() && !part.starts_with('.')),
            "{path:?}"
        );
        shown(file.text());
    }
    assert!(files.is_sorted_by(|one, other| one.path() < other.path()));
    let paths: BTreeSet<String> = files
        .iter()
        .map(|file| file.path().to_ascii_lowercase())
        .collect();
    assert_eq!(paths.len(), files.len());
    let read = |_: &File| Ok(());
    assert_eq!(generator.kept(model, read), Ok(files));
}

/// The character of the code point `digits` writes, in base 16.
fn point(digits: &str) -> Option<char> {
    u32::from_str_radix(digits, 16)
        .ok()
        .and_then(char::from_u32)
}

/// The character Java's escapes write after the `\u` of the first, one or the
/// two units of its UTF-16, and what follows it.
fn units(rest: &str) -> Option<(char, &str)> {
    let unit = |rest: &str| u16::from_str_radix(rest.get(..4)?, 16).ok();
    let first = unit(rest)?;
    let second = rest.get(4..)?.strip_prefix("\\u").and_then(unit);
    let units = [first].into_iter().chain(second);
    let character = char::decode_utf16(units).next()?.ok()?;
    let length = if character.len_utf16() == 1 { 4 } else { 10 };
    Some((character, rest.get(length..)?))
}

/// What `language` reads of `literal`, a string literal and nothing after it,
/// by the escapes each has in common with what is written here.
fn read(language: Language, literal: &str) -> Option<String> {
    let mark = literal
        .chars()
        .next()
        .filter(|mark| "'\"".contains(*mark))?;
    let mut rest = literal.get(1..)?;
    let mut text = String::new();
    // PHP reads two escapes in single quotes, and a variable in double ones.
    let plain = language == Language::Php && mark == '\'';
    let filled = language == Language::Php && mark == '"';
    loop {
        let character = rest.chars().next()?;
        rest = rest.get(character.len_utf8()..)?;
        if character == mark {
            return rest.is_empty().then_some(text);
        }
        if hides(character) || (filled && character == '$') {
            return None;
        }
        if character != '\\' {
            text.push(character);
            continue;
        }
        let escape = rest.chars().next()?;
        rest = rest.get(escape.len_utf8()..)?;
        let digits = match escape {
            '\\' => {
                text.push('\\');
                continue;
            }
            _ if escape == mark || (filled && escape == '$') => {
                text.push(escape);
                continue;
            }
            _ if plain => return None,
            'n' | 'r' | 't' => {
                text.push(match escape {
                    'n' => '\n',
                    'r' => '\r',
                    _ => '\t',
                });
                continue;
            }
            'u' if language == Language::Java => {
                let (character, after) = units(rest)?;
                text.push(character);
                rest = after;
                continue;
            }
            'u' if rest.starts_with('{')
                && !matches!(language, Language::Python | Language::Go) =>
            {
                let end = rest.find('}')?;
                let digits = rest.get(1..end)?;
                rest = rest.get(end + 1..)?;
                digits
            }
            'x' | 'u' | 'U'
                if matches!(
                    language,
                    Language::Python | Language::TypeScript | Language::Go
                ) =>
            {
                let length = match escape {
                    // Go reads a byte there, and no character.
                    'x' if language == Language::Go => return None,
                    'x' => 2,
                    'u' => 4,
                    _ if language == Language::TypeScript => return None,
                    _ => 8,
                };
                let digits = rest.get(..length)?;
                rest = rest.get(length..)?;
                digits
            }
            _ => return None,
        };
        text.push(point(digits)?);
    }
}

/// `text` as what `language` writes of a stranger's words.
fn words(text: &str, language: Language, style: Style) {
    let literal = language.literal(text, style);
    assert_eq!(read(language, &literal).as_deref(), Some(text), "{literal}");

    let name = property(text, style);
    let typescript = Language::TypeScript;
    let quoted = name
        .strip_prefix('[')
        .and_then(|name| name.strip_suffix(']'))
        .unwrap_or(&name);
    assert!(
        name == text || read(typescript, quoted).as_deref() == Some(text),
        "{name}"
    );

    for place in Place::ALL {
        for casing in [Casing::Camel, Casing::Pascal, Casing::Snake] {
            let Some(name) = language.identifier(text, casing, place) else {
                assert!(!text.contains(|one: char| one.is_ascii_alphanumeric()));
                continue;
            };
            assert!(!language.is_reserved(&name, place), "{name}");
            let bare = name.strip_prefix("r#").unwrap_or(&name);
            assert!(
                !bare.starts_with(|first: char| first.is_ascii_digit())
                    && bare
                        .chars()
                        .all(|one| one.is_ascii_alphanumeric() || one == '_'),
                "{name}"
            );
        }
    }

    comments(text, language);
    comments(&inert(text), language);
}

/// `text` as a comment and as a doc comment, which it does not end.
fn comments(text: &str, language: Language) {
    let mut writer = Writer::new(language);
    writer.comment(text);
    let comment = writer.finish();
    shown(&comment);
    let mark = if language == Language::Python {
        "#"
    } else {
        "//"
    };
    assert!(
        comment.lines().all(|line| line.starts_with(mark)),
        "{comment}"
    );
    assert!(language != Language::Php || !comment.contains("?>"));

    let mut writer = Writer::new(language);
    writer.doc(text);
    let doc = writer.finish();
    shown(&doc);
    match language {
        Language::Rust | Language::Swift => {
            assert!(doc.lines().all(|line| line.starts_with("///")), "{doc}");
        }
        Language::Go => {
            assert!(doc.lines().all(|line| line.starts_with("//")), "{doc}");
        }
        Language::Php | Language::TypeScript | Language::Java => {
            // Java reads an escape in a comment too, and its doc writes none.
            assert!(language != Language::Java || !doc.contains('\\'), "{doc}");
            assert!(doc.starts_with("/**"), "{doc}");
            // `/**/` would open and close a comment of no doc.
            let end = doc.get(3..).and_then(|rest| rest.find("*/"));
            assert_eq!(
                end.map(|end| end + 3 + "*/\n".len()),
                Some(doc.len()),
                "{doc}"
            );
        }
        Language::Python => assert!(docstring(&doc), "{doc}"),
        other => panic!("what {other:?}'s doc is, is not known here"),
    }
}

/// Whether `doc` is one string of Python in three quotes, which ends where
/// the text does.
fn docstring(doc: &str) -> bool {
    let Some(mut rest) = doc.strip_prefix("\"\"\"") else {
        return false;
    };
    while let Some(character) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("\"\"\"") {
            return after == "\n";
        }
        let mut length = character.len_utf8();
        if character == '\\' {
            length += rest[length..].chars().next().map_or(0, char::len_utf8);
        }
        rest = &rest[length..];
    }
    false
}

fuzz_target!(|data: &[u8]| {
    let Some((&[how, asked], rest)) = data.split_first_chunk::<2>() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let language = Language::ALL[usize::from(how >> 4) % Language::ALL.len()];
    let quote = if how & 4 == 0 {
        Quote::Single
    } else {
        Quote::Double
    };
    let style = Style::default().prefer(quote).ascii(how & 8 != 0);
    words(text, language, style);

    let (root, schema) = text.split_once('\n').unwrap_or(("", text));
    // Small enough that every input is read in a moment.
    let limits = Limits::new().schemas(1_000).nesting(32).work(100_000);
    let Ok(read) = Schema::read_marking("", &[("", schema)], limits, SECRET) else {
        return;
    };
    if let Ok(model) = read.model() {
        files(&model, language, asked, root);
    }
});
