//! `lunarlight_facts` reads any text as Blade, PHP, Vue, JavaScript and
//! TypeScript without stopping the process, and every fact it answers with
//! is where it says.
//!
//! The first byte picks the language; the rest is the source. Every
//! location of every fact, of every value inside one and of every error is
//! bytes of the source that begin and end between two characters, on the
//! line and at the column a person counts to its first byte. A fact that
//! names another by its place names one that is there: the declaration it
//! is in, the call or the attribute a literal is an argument of, and the
//! parameter a value is. No declaration is inside itself, nothing joined is
//! joined of what is joined, and nothing chosen is chosen among choices.
//! What a lookup finds is what it was asked for, and the blocks of a
//! component of Vue are each around what is inside them.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_facts::script::{self, Dialect};
use lunarlight_facts::{Argument, Facts, Kind, Location, Piece, Position, Text, Value, blade, php};

/// How many languages the first byte picks among.
const LANGUAGES: u8 = 7;

fuzz_target!(|data: &[u8]| {
    let Some((language, rest)) = data.split_first() else {
        return;
    };
    let Ok(source) = std::str::from_utf8(rest) else {
        return;
    };
    let facts = match language % LANGUAGES {
        0 => blade::read(source),
        1 => php::read(source),
        2 => {
            blocks(source);
            script::read(source, Dialect::Vue)
        }
        3 => script::read(source, Dialect::JavaScript),
        4 => script::read(source, Dialect::TypeScript),
        5 => script::read(source, Dialect::Tsx),
        _ => script::read(source, Dialect::Declarations),
    };
    Read::of(source, &facts).facts();
    lookups(&facts);
});

/// A source and the facts read from it.
struct Read<'r> {
    source: &'r str,
    facts: &'r Facts,
    /// The byte each line starts at.
    lines: Vec<usize>,
}

impl<'r> Read<'r> {
    fn of(source: &'r str, facts: &'r Facts) -> Self {
        let starts = source.match_indices('\n').map(|(at, _)| at + 1);
        Self {
            source,
            facts,
            lines: std::iter::once(0).chain(starts).collect(),
        }
    }

    /// Every fact, held to what it says of itself.
    fn facts(&self) {
        let facts = self.facts;
        for (index, declaration) in facts.declarations.iter().enumerate() {
            self.place(&declaration.at);
            self.within(declaration.within);
            let mut around = facts.around(declaration.within);
            assert!(
                around.all(|(at, _)| at != index),
                "a declaration is inside itself"
            );
            for parent in &declaration.parents {
                self.place(&parent.at);
            }
            for parameter in &declaration.parameters {
                self.place(&parameter.at);
                self.values(parameter.default.as_ref());
            }
        }
        for call in &facts.calls {
            self.place(&call.at);
            self.within(call.within);
            if let Some(on) = &call.on {
                self.place(on);
            }
            self.arguments(&call.arguments);
        }
        for attribute in &facts.attributes {
            self.place(&attribute.at);
            self.within(attribute.within);
            self.arguments(&attribute.arguments);
        }
        for literal in &facts.strings {
            self.place(&literal.at);
            self.within(literal.within);
            self.text(&literal.text);
            let arguments = match literal.position {
                Position::Argument { call, index } => {
                    let call = facts.calls.get(call).expect("the call is there");
                    Some((&call.arguments, index))
                }
                Position::Attribute { attribute, index } => {
                    let attribute = facts.attributes.get(attribute);
                    Some((&attribute.expect("the attribute is there").arguments, index))
                }
                _ => None,
            };
            if let Some((arguments, index)) = arguments {
                assert!(index < arguments.len(), "the argument is there");
            }
        }
        for exit in &facts.exits {
            self.place(&exit.at);
            self.within(exit.within);
            self.values(exit.value.as_ref());
        }
        for binding in &facts.bindings {
            self.place(&binding.at);
            self.within(binding.within);
            self.values(binding.value.as_ref());
            self.values(binding.default.as_ref());
        }
        for import in &facts.imports {
            self.place(&import.at);
        }
        for error in &facts.errors {
            self.place(error.at());
            assert!(!error.kind().is_empty());
            let _ = error.message();
        }
    }

    /// A location is bytes of the source between two characters, and its
    /// line and column are those of its first byte, both from 1: a line
    /// ends at `\n`, and a column counts characters.
    fn place(&self, at: &Location) {
        assert!(at.start <= at.end && at.end <= self.source.len(), "{at:?}");
        assert_eq!(at.range(), at.start..at.end);
        assert!(
            at.text(self.source).is_some(),
            "{at:?} is inside a character"
        );
        let line = self.lines.partition_point(|start| *start <= at.start);
        assert_eq!(at.position.line, line, "{at:?}");
        let start = line.checked_sub(1).and_then(|line| self.lines.get(line));
        let before = start.and_then(|start| self.source.get(*start..at.start));
        let column = before.map(|before| before.chars().count() + 1);
        assert_eq!(Some(at.position.column), column, "{at:?}");
    }

    /// A fact is in a declaration that is there.
    fn within(&self, within: Option<usize>) {
        assert!(within.is_none_or(|at| at < self.facts.declarations.len()));
    }

    fn arguments(&self, arguments: &[Argument]) {
        for argument in arguments {
            self.values(Some(&argument.value));
        }
    }

    /// A value and every value inside it, walked without a call for each
    /// level, so one nested as deep as a source can nest is walked whole.
    fn values(&self, value: Option<&Value>) {
        let mut pending: Vec<&Value> = value.into_iter().collect();
        while let Some(value) = pending.pop() {
            self.place(&value.at);
            match &value.kind {
                Kind::Text(text) => self.text(text),
                Kind::Array(elements) => {
                    for element in elements {
                        self.place(&element.at);
                        pending.extend(element.key.as_ref());
                        pending.push(&element.value);
                    }
                }
                Kind::Parameter { declaration, index } => {
                    let function = self.facts.declarations.get(*declaration);
                    let function = function.expect("the function is there");
                    assert!(*index < function.parameters.len(), "the parameter is there");
                }
                Kind::Joined(joined) => {
                    assert!(
                        !joined
                            .iter()
                            .any(|part| matches!(part.kind, Kind::Joined(_)))
                    );
                    pending.extend(joined);
                }
                Kind::Choice(choices) => {
                    assert!(
                        !choices
                            .iter()
                            .any(|one| matches!(one.kind, Kind::Choice(_)))
                    );
                    pending.extend(choices);
                }
                _ => {}
            }
        }
    }

    /// The expressions of a literal are where they say, and its text is
    /// known from the source alone only where it holds none.
    fn text(&self, text: &Text) {
        let mut expressions = 0_usize;
        for piece in &text.pieces {
            if let Piece::Expression(at) = piece {
                self.place(at);
                expressions += 1;
            }
        }
        assert!(text.value().is_none() || expressions == 0);
        // Printed, it says how long it is and never what it says.
        let shown = format!("{text:?}");
        if let Some(said) = text.value().filter(|said| told(said)) {
            assert!(!shown.contains(said), "a text is shown");
        }
    }
}

/// Whether `said` is long enough to be told from the words a literal is
/// printed with, and of letters alone, which none of those words runs to.
fn told(said: &str) -> bool {
    said.len() >= 16 && said.bytes().all(|byte| byte.is_ascii_lowercase())
}

/// What a lookup finds is what it was asked for: the call at a value's
/// bytes, the literals that start inside it, and a binding of the name.
fn lookups(facts: &Facts) {
    let lookup = facts.lookup();
    for call in &facts.calls {
        for argument in &call.arguments {
            let value = &argument.value;
            if let Some(found) = lookup.call(value) {
                assert_eq!(found.at.range(), value.at.range());
            }
            for literal in lookup.literals(value) {
                assert!(value.at.range().contains(&literal.at.start));
            }
        }
        if let Some(name) = &call.name {
            if let Some(binding) = lookup.binding(name, call) {
                assert_eq!(&binding.name, name);
            }
        }
    }
}

/// The blocks at the top of a component of Vue: each where it says, and
/// around what is inside it.
fn blocks(source: &str) {
    let facts = Facts::default();
    let read = Read::of(source, &facts);
    for block in script::blocks(source) {
        read.place(&block.at);
        read.place(&block.inside);
        assert!(block.at.start <= block.inside.start && block.inside.end <= block.at.end);
        for (name, value) in &block.attributes {
            let _ = block.attribute(name);
            if let Some(value) = value {
                read.text(value);
            }
        }
    }
}
