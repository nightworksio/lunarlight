//! The arguments a message needs.

use std::collections::{BTreeMap, BTreeSet};

use crate::tree::{Expression, Function, Message, Operand, Part, Setting, Span};

/// A value a message needs to be given.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Argument {
    /// Its name.
    pub name: String,
    /// What the message takes it for. There is nothing here when it is written
    /// as it is, or when only a function of the application's own takes it.
    pub kinds: BTreeSet<ArgumentKind>,
    /// Where it is first needed.
    pub span: Span,
}

/// What a message takes an argument for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum ArgumentKind {
    /// Text.
    Text,
    /// A number.
    Number,
    /// A date, a time or both.
    DateTime,
}

impl ArgumentKind {
    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::DateTime => "date_time",
        }
    }

    /// What a function takes.
    fn of(function: &Function) -> Option<Self> {
        match function.name.as_str() {
            "string" => Some(Self::Text),
            "number" | "integer" | "offset" | "percent" | "currency" | "unit" | "icu:number"
            | "icu:spellout" | "icu:ordinal" | "icu:duration" => Some(Self::Number),
            "date" | "time" | "datetime" | "icu:date" | "icu:time" => Some(Self::DateTime),
            _ => None,
        }
    }
}

impl Message {
    /// The arguments the message needs, by name.
    #[must_use]
    pub fn arguments(&self) -> Vec<Argument> {
        let mut needs = Needs::default();
        for declaration in self.declarations() {
            needs.expression(&declaration.value);
            if !declaration.input {
                let about = needs.about(&declaration.value);
                needs.locals.insert(&declaration.name, about);
            }
        }
        needs.pattern(self.pattern());
        needs.found.into_values().collect()
    }
}

#[derive(Default)]
struct Needs<'m> {
    found: BTreeMap<&'m str, Argument>,
    /// The variables the message makes itself. One that is only another name
    /// for an argument has that argument here.
    locals: BTreeMap<&'m str, Option<&'m str>>,
}

impl<'m> Needs<'m> {
    /// The argument a variable is, if it is one.
    fn argument(&self, name: &'m str) -> Option<&'m str> {
        self.locals.get(name).copied().unwrap_or(Some(name))
    }

    /// The argument this is only another name for.
    fn about(&self, expression: &'m Expression) -> Option<&'m str> {
        match (&expression.operand, &expression.function) {
            (Some(Operand::Variable(name)), None) => self.argument(name),
            _ => None,
        }
    }

    fn pattern(&mut self, pattern: &'m [Part]) {
        for part in pattern {
            match part {
                Part::Text(_) => {}
                Part::Expression(expression) => self.expression(expression),
                Part::Markup(markup) => self.options(&markup.options),
                Part::Select(select) => {
                    for selector in &select.selectors {
                        self.expression(selector);
                    }
                    for variant in &select.variants {
                        self.pattern(&variant.pattern);
                    }
                }
            }
        }
    }

    fn expression(&mut self, expression: &'m Expression) {
        let function = expression.function.as_ref();
        if let Some(operand) = &expression.operand {
            let kind = function.and_then(ArgumentKind::of);
            self.operand(operand, kind, &expression.span);
        }
        self.options(function.map_or(&[], |function| &function.options));
    }

    fn options(&mut self, options: &'m [Setting]) {
        for option in options {
            self.operand(&option.value, None, &option.span);
        }
    }

    fn operand(&mut self, operand: &'m Operand, kind: Option<ArgumentKind>, span: &Span) {
        let Operand::Variable(name) = operand else {
            return;
        };
        if let Some(name) = self.argument(name) {
            let argument = self.found.entry(name).or_insert_with(|| Argument {
                name: name.to_owned(),
                kinds: BTreeSet::new(),
                span: span.clone(),
            });
            argument.kinds.extend(kind);
        }
    }
}
