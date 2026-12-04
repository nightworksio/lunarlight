//! A message and its errors, short enough to write in a test.

use std::fmt::Write;

use crate::{
    Attribute, Expression, Key, MarkupKind, Message, Operand, Part, Select, Setting, Syntax,
};

/// What `text` is read as, or what is wrong with it.
pub(crate) fn read(text: &str, syntax: Syntax) -> String {
    match Message::parse(text, syntax) {
        Ok(message) => show(&message),
        Err(errors) => errors
            .iter()
            .map(|error| format!("{} {:?}", error.kind.name(), error.span))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn show(message: &Message) -> String {
    let mut shown = String::new();
    for declaration in message.declarations() {
        let how = if declaration.input { "input" } else { "local" };
        write!(shown, "{how} {}=", declaration.name).unwrap();
        expression(&mut shown, &declaration.value);
        shown.push(' ');
    }
    pattern(&mut shown, message.pattern());
    shown
}

fn pattern(shown: &mut String, parts: &[Part]) {
    for part in parts {
        match part {
            Part::Text(text) => write!(shown, "{:?}", text.text).unwrap(),
            Part::Expression(value) => expression(shown, value),
            Part::Markup(markup) => {
                let sign = match markup.kind {
                    MarkupKind::Open => "#",
                    MarkupKind::Close => "/",
                    MarkupKind::Standalone => "#/",
                };
                write!(shown, "[{sign}{}", markup.name).unwrap();
                options(shown, &markup.options);
                attributes(shown, &markup.attributes);
                shown.push(']');
            }
            Part::Select(value) => select(shown, value),
        }
    }
}

fn select(shown: &mut String, select: &Select) {
    shown.push('<');
    for selector in &select.selectors {
        expression(shown, selector);
    }
    for variant in &select.variants {
        for key in &variant.keys {
            match key {
                Key::Any => shown.push_str(" *"),
                Key::Literal(key) => write!(shown, " {key}").unwrap(),
            }
        }
        shown.push(':');
        pattern(shown, &variant.pattern);
    }
    shown.push('>');
}

fn expression(shown: &mut String, expression: &Expression) {
    shown.push('[');
    if let Some(value) = &expression.operand {
        operand(shown, value);
    }
    if let Some(function) = &expression.function {
        write!(shown, ":{}", function.name).unwrap();
        options(shown, &function.options);
    }
    attributes(shown, &expression.attributes);
    shown.push(']');
}

fn options(shown: &mut String, options: &[Setting]) {
    for option in options {
        write!(shown, " {}=", option.name).unwrap();
        operand(shown, &option.value);
    }
}

fn operand(shown: &mut String, value: &Operand) {
    match value {
        Operand::Literal(literal) => write!(shown, "{literal:?}").unwrap(),
        Operand::Variable(name) => write!(shown, "${name}").unwrap(),
    }
}

fn attributes(shown: &mut String, attributes: &[Attribute]) {
    for Attribute { name, value } in attributes {
        write!(shown, " @{name}={value:?}").unwrap();
    }
}
