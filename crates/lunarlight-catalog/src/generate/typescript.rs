//! A module of a TypeScript package, over `@nightworksio/lunarlight-said`.

use lunarlight_codegen::{Indent, Language, Place, Quote, Style, Writer};
use lunarlight_said::Marking;

use super::sentence::{How, Piece, Sentence, When};
use super::{Told, camel, doc};
use crate::{ArgumentKind, Entry};

/// The comment at the head of the module.
const HEAD: &str = concat!(
    "What this package says to a person, each message a function of its arguments.\n",
    "\n",
    "Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by\n",
    "hand: a test fails where the two differ.",
);

/// The name a module imports `lunarlight-said` under.
const SAID: &str = "said";

/// The names a module or a function has of its own, which no argument has.
const OWN: [&str; 2] = [SAID, "given"];

pub(super) fn module(told: &[&Told<'_>]) -> String {
    let mut writer = Writer::indented(Language::TypeScript, Indent::Spaces(4));
    writer
        .comment(HEAD)
        .blank()
        .line("import * as said from '@nightworksio/lunarlight-said';");
    for one in told {
        writer.blank();
        function(&mut writer, one);
    }
    writer.finish()
}

fn function(writer: &mut Writer, one: &Told<'_>) {
    let (id, entry) = (literal(&one.id), one.entry);
    let Sentence { chosen, otherwise } = &one.sentence;
    let parameters: Vec<String> = entry
        .arguments()
        .iter()
        .map(|argument| {
            format!(
                "{}: {}",
                variable(argument.name()),
                ty(argument.kind(), one.open)
            )
        })
        .collect();
    writer.doc(&doc(one)).open(&format!(
        "export function {}({}): said.{} {{",
        named(entry.id()),
        parameters.join(", "),
        one.answered()
    ));
    let message = |pieces: &[Piece]| {
        format!(
            "return new said.{}({id}, {}",
            one.answered(),
            english(pieces)
        )
    };
    if chosen.is_empty() && entry.arguments().is_empty() {
        writer.line(&format!("{});", message(otherwise)));
    } else if chosen.is_empty() {
        writer.open(&format!("{}, [", message(otherwise)));
        given(writer, entry);
        writer.close("]);");
    } else {
        writer.open("const given = [");
        given(writer, entry);
        writer.close("];");
        for (when, pieces) in chosen {
            let asked: Vec<String> = when.iter().map(condition).collect();
            writer.open(&format!("if ({}) {{", asked.join(" && ")));
            writer
                .line(&format!("{}, given);", message(pieces)))
                .close("}");
        }
        writer.line(&format!("{}, given);", message(otherwise)));
    }
    writer.close("}");
}

/// The name of the function of the message `id`: one that is the module's own
/// name for `lunarlight-said`, or that the language keeps, has a `_` after it.
fn named(id: &str) -> String {
    let cased = camel(id);
    if cased == SAID {
        format!("{cased}_")
    } else {
        Language::TypeScript
            .unreserved(&cased, Place::Function)
            .into_owned()
    }
}

/// A line for each argument, given under its name.
fn given(writer: &mut Writer, entry: &Entry) {
    for argument in entry.arguments() {
        let marked = match argument.marking() {
            Marking::Public => "publicly",
            Marking::Private => "privately",
        };
        let name = variable(argument.name());
        let value = match argument.kind() {
            ArgumentKind::Text => format!("said.text({name})"),
            ArgumentKind::Phrase => format!("said.phrase({name})"),
            ArgumentKind::Whole => format!("said.whole({name})"),
            ArgumentKind::Lasting => format!("said.lasting({name})"),
            ArgumentKind::Bytes => format!("said.bytes({name})"),
            ArgumentKind::List => format!("said.list({name})"),
            ArgumentKind::Name => format!("said.name({name})"),
            ArgumentKind::Message => format!("said.nested({name}.said)"),
            ArgumentKind::Decimal | ArgumentKind::Instant => name,
        };
        writer.line(&format!(
            "said.{marked}({}, {value}),",
            literal(argument.name())
        ));
    }
}

/// The type of a parameter of `kind`: a message within one that is `open` is
/// open too.
const fn ty(kind: ArgumentKind, open: bool) -> &'static str {
    match kind {
        ArgumentKind::Text | ArgumentKind::Phrase | ArgumentKind::Name => "string",
        ArgumentKind::Whole => "number | bigint",
        ArgumentKind::Lasting | ArgumentKind::Bytes => "number",
        ArgumentKind::List => "readonly string[]",
        ArgumentKind::Decimal => "said.Decimal",
        ArgumentKind::Instant => "said.Instant",
        ArgumentKind::Message if open => "said.Sentence",
        ArgumentKind::Message => "said.Message",
    }
}

fn condition(when: &When) -> String {
    match when {
        When::Exactly(name, number) => format!("String({}) === '{number}'", variable(name)),
        When::One(name) => format!("said.one({})", variable(name)),
        When::Many(name) => format!("said.many({})", variable(name)),
        When::Is(name, _, text) => format!("{} === {}", variable(name), literal(text)),
    }
}

/// The name of the argument `name` in the function: one that is taken, or
/// that the language keeps, has a `_` after it.
fn variable(name: &str) -> String {
    let cased = camel(name);
    if OWN.contains(&cased.as_str()) {
        format!("{cased}_")
    } else {
        Language::TypeScript
            .unreserved(&cased, Place::Variable)
            .into_owned()
    }
}

/// `text` as a TypeScript string: a raw template where it holds a
/// backslash that one writes as it is, so that the backslash is written
/// once, and a literal otherwise.
fn literal(text: &str) -> String {
    if raw(text) {
        format!("String.raw`{text}`")
    } else {
        quoted(text)
    }
}

/// `text` as a TypeScript literal in quotes.
fn quoted(text: &str) -> String {
    Language::TypeScript.literal(text, Style::default().prefer(Quote::Single))
}

/// Whether a raw template writes `text` as it is, with a backslash it
/// would escape in quotes: it holds one, but not at its end, where it
/// would escape the backtick that closes the template; no backtick or
/// `${`, which would end the template or open a value in it; and no other
/// character that is escaped in quotes.
fn raw(text: &str) -> bool {
    let bare = text.replace('\\', "");
    let written = quoted(&bare);
    text.contains('\\')
        && !text.ends_with('\\')
        && !text.contains('`')
        && !text.contains("${")
        && written.get(1..written.len().saturating_sub(1)) == Some(bare.as_str())
}

/// The expression that writes a sentence as a string: a literal of words
/// alone, a value alone as it is, and a template of anything else.
fn english(pieces: &[Piece]) -> String {
    match pieces {
        [Piece::Value(name, ArgumentKind::Whole, How::Plain)] => {
            return format!("String({})", variable(name));
        }
        [Piece::Value(name, kind, how)] => return value(name, *kind, *how),
        _ => {}
    }
    let mut template = String::new();
    let mut words = String::new();
    for piece in pieces {
        match piece {
            Piece::Words(said) => {
                words.push_str(said);
                template.push_str(&within(said));
            }
            Piece::Value(name, kind, how) => {
                template.push_str("${");
                template.push_str(&value(name, *kind, *how));
                template.push('}');
            }
        }
    }
    if pieces.iter().all(|piece| matches!(piece, Piece::Words(_))) {
        literal(&words)
    } else {
        format!("`{template}`")
    }
}

/// `words` within a template: each character as a literal escapes it but a
/// quote, which is itself there, and each that would end the template or
/// open a value escaped besides.
fn within(words: &str) -> String {
    let mut written = String::new();
    for character in words.chars() {
        match character {
            '\'' | '"' => written.push(character),
            _ => {
                let quoted = quoted(character.encode_utf8(&mut [0; 4]));
                written.push_str(quoted.trim_matches('\''));
            }
        }
    }
    written.replace('`', "\\`").replace("${", "\\${")
}

/// The value of the argument `name`, which is a `kind`, as a sentence
/// writes it.
fn value(name: &str, kind: ArgumentKind, how: How) -> String {
    let read = variable(name);
    match (how, kind) {
        (How::Quoted, _) => format!("said.quoted({read})"),
        (How::Grouped, _) => format!("said.grouped({read})"),
        (How::Plain, ArgumentKind::Lasting) => format!("said.lasted({read})"),
        (How::Plain, ArgumentKind::Bytes) => format!("said.sized({read})"),
        (How::Plain, ArgumentKind::List) => format!("said.listed({read})"),
        (How::Plain, ArgumentKind::Decimal | ArgumentKind::Instant) => format!("{read}.value"),
        (How::Plain, ArgumentKind::Message) => format!("{read}.english"),
        (How::Plain, _) => read,
    }
}
