//! A message as a sentence of code: its pieces, and which of several is
//! said.

use lunarlight_messageformat::{
    Expression, Function, Key, Message, Operand, Part, Select, Setting, Variant,
};

use crate::fit::used;
use crate::{ArgumentKind, Entry, QUOTED};

/// A piece of a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Piece {
    /// Words of the message.
    Words(String),
    /// The argument of this name and this kind, written so.
    Value(String, ArgumentKind, How),
}

/// The characters of ASCII that Unicode has a second of, which its one form
/// (NFC) makes the first of: the Kelvin sign is a `K`, the Greek question
/// mark a `;` and the Greek varia a grave accent. A key with one of them is
/// chosen by either, and code compares a text as it came.
const FOLDED: [char; 3] = ['K', ';', '`'];

/// How an argument is written into a sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum How {
    /// As it is written plainly.
    Plain,
    /// A text in double quotes, what hides in it escaped.
    Quoted,
    /// A whole number, a comma between each three digits.
    Grouped,
}

/// What has to hold for a variant to be said, beside those before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum When {
    /// The whole number of this name is this one.
    Exactly(String, i128),
    /// English counts the whole number of this name in the singular.
    One(String),
    /// English counts it in the plural.
    Many(String),
    /// The text or the name of this name, as its kind says, is this one.
    Is(String, ArgumentKind, String),
}

/// A message as code says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Sentence {
    /// Each variant that is said only where all of its conditions hold, in
    /// the order they are asked.
    pub(super) chosen: Vec<(Vec<When>, Vec<Piece>)>,
    /// What is said otherwise.
    pub(super) otherwise: Vec<Piece>,
}

impl Sentence {
    /// The sentence `message` is, the message of `entry`, or why no code is
    /// written for it.
    pub(super) fn of(entry: &Entry, message: &Message) -> Result<Self, String> {
        if message.declarations().iter().any(|one| !one.input) {
            return Err("it declares a .local, which no code is written for".to_owned());
        }
        let writer = Writer { entry, message };
        let [Part::Select(select)] = message.pattern() else {
            return Ok(Self {
                chosen: Vec::new(),
                otherwise: writer.pieces(message.pattern())?,
            });
        };
        writer.select(select)
    }
}

struct Writer<'m> {
    entry: &'m Entry,
    message: &'m Message,
}

impl Writer<'_> {
    /// The variants in the order they are asked. The best one is the one
    /// whose first key fits closest, then its second: a value itself before
    /// a plural category, and that before `*`. Two keys that fit equally
    /// close never both hold, so asking in that order finds the best first.
    fn select(&self, select: &Select) -> Result<Sentence, String> {
        let mut variants: Vec<&Variant> = select.variants.iter().collect();
        variants.sort_by_key(|variant| variant.keys.iter().map(rank).collect::<Vec<u8>>());
        let mut chosen = Vec::new();
        for variant in variants {
            let when = self.when(&select.selectors, variant)?;
            chosen.push((when, self.pieces(&variant.pattern)?));
        }
        // A message that can be read has a variant of `*` alone, which is
        // the last.
        let otherwise = chosen.pop().map(|(_, pieces)| pieces);
        Ok(Sentence {
            chosen,
            otherwise: otherwise.unwrap_or_default(),
        })
    }

    fn when(&self, selectors: &[Expression], variant: &Variant) -> Result<Vec<When>, String> {
        let mut when = Vec::new();
        for ((name, _), key) in selectors.iter().filter_map(used).zip(&variant.keys) {
            let Key::Literal(key) = key else {
                continue;
            };
            let name = name.to_owned();
            when.push(match self.kind(&name)? {
                kind @ (ArgumentKind::Text | ArgumentKind::Phrase | ArgumentKind::Name) => {
                    if self.how(&name, None)? != How::Plain {
                        return Err(format!("it chooses by ${name}, which is quoted"));
                    }
                    // A key is compared in one form of Unicode, and code
                    // compares the text as it came.
                    if !key.is_ascii() {
                        return Err(format!("it chooses by {key:?}, which is not ASCII"));
                    }
                    if key.contains(FOLDED) {
                        let what = "which a text beyond ASCII is read as too";
                        return Err(format!("it chooses by {key:?}, {what}"));
                    }
                    When::Is(name, kind, key.clone())
                }
                ArgumentKind::Whole => {
                    self.how(&name, None)?;
                    match (key.as_str(), key.parse::<i128>()) {
                        ("one", _) => When::One(name),
                        ("other", _) => When::Many(name),
                        // A key is the number as it is written, so `-0` is
                        // never chosen.
                        (_, Ok(number)) if number.to_string() == *key => {
                            When::Exactly(name, number)
                        }
                        _ => return Err(format!("no whole number is {key}")),
                    }
                }
                other => {
                    let kind = other.name();
                    return Err(format!("it chooses by ${name}, whose kind is {kind}"));
                }
            });
        }
        Ok(when)
    }

    fn kind(&self, name: &str) -> Result<ArgumentKind, String> {
        let mut arguments = self.entry.arguments().iter();
        let declared = arguments.find(|declared| declared.name() == name);
        declared
            .map(crate::Declared::kind)
            .ok_or_else(|| format!("${name} is not declared"))
    }

    /// The pieces of `pattern`, words beside words as one: what two of them
    /// open together, as `$` and `{` do in a template, is found in one alone.
    fn pieces(&self, pattern: &[Part]) -> Result<Vec<Piece>, String> {
        let mut pieces = Vec::new();
        for part in pattern {
            let piece = self.piece(part)?;
            if let (Piece::Words(more), Some(Piece::Words(words))) = (&piece, pieces.last_mut()) {
                words.push_str(more);
            } else {
                pieces.push(piece);
            }
        }
        Ok(pieces)
    }

    fn piece(&self, part: &Part) -> Result<Piece, String> {
        match part {
            Part::Text(text) => Ok(Piece::Words(text.text.clone())),
            Part::Markup(_) | Part::Select(_) => {
                Err("it has markup, which no code is written for".to_owned())
            }
            Part::Expression(expression) => match &expression.operand {
                Some(Operand::Variable(name)) => {
                    let how = self.how(name, expression.function.as_ref())?;
                    Ok(Piece::Value(name.clone(), self.kind(name)?, how))
                }
                Some(Operand::Literal(text)) if expression.function.is_none() => {
                    Ok(Piece::Words(text.clone()))
                }
                _ => Err("it writes a function of no argument".to_owned()),
            },
        }
    }

    /// How the argument `name` is written by `function`, or where there is
    /// none, by the function an `.input` declares it with.
    ///
    /// Where there are both, the declared one is run first: what it makes of
    /// the value is what `function` is given, with its options, each of which
    /// holds unless `function` says otherwise.
    fn how(&self, name: &str, function: Option<&Function>) -> Result<How, String> {
        let mut inputs = self.message.declarations().iter();
        let declared = inputs
            .find(|input| input.name == name)
            .and_then(|input| input.value.function.as_ref());
        if let (Some(function), Some(_)) = (function, declared) {
            let first = self.how(name, None)?;
            let then = self.written(name, function)?;
            return match (first, then) {
                (How::Quoted, _) => Err(format!("it writes ${name} once it is quoted")),
                (How::Plain, How::Grouped) => Ok(How::Plain),
                _ => Ok(then),
            };
        }
        let Some(function) = function.or(declared) else {
            let kind = self.kind(name)?;
            return Ok(match kind {
                ArgumentKind::Whole => How::Grouped,
                _ => How::Plain,
            });
        };
        self.written(name, function)
    }

    /// How `function` alone writes the argument `name`.
    fn written(&self, name: &str, function: &Function) -> Result<How, String> {
        let options = function.options.as_slice();
        match (self.kind(name)?, function.name.as_str(), options) {
            (ArgumentKind::Text | ArgumentKind::Phrase | ArgumentKind::Name, "string", []) => {
                Ok(How::Plain)
            }
            (ArgumentKind::Text, QUOTED, []) => Ok(How::Quoted),
            (ArgumentKind::Whole, "integer" | "number", []) => Ok(How::Grouped),
            (ArgumentKind::Whole, "integer" | "number", [only]) if ungrouped(only) => {
                Ok(How::Plain)
            }
            _ => Err(format!(
                "it writes ${name} with :{}, as only a locale's data can",
                function.name
            )),
        }
    }
}

/// Whether `option` leaves the digits of a number in one run.
fn ungrouped(option: &Setting) -> bool {
    option.name == "useGrouping" && option.value == Operand::Literal("never".to_owned())
}

/// How close a key fits, the closest first.
fn rank(key: &Key) -> u8 {
    match key {
        Key::Literal(key) if matches!(key.as_str(), "one" | "other") => 1,
        Key::Literal(_) => 0,
        Key::Any => 2,
    }
}
