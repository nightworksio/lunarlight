//! A component written as content lines, each folded, each ended with
//! `\r\n`.
//!
//! Nothing that is written can end a line early: a name is held to letters,
//! digits and `-`, a parameter's value is written as RFC 6868 writes it and
//! quoted where it must be, and a value with a control character but the
//! tab is refused. A text is escaped when its property is made, so none of
//! its own reaches here.

use crate::error::{Error, Kind};
use crate::line::fold;
use crate::read::is_name;
use crate::text::{control, param_written};
use crate::tree::{Component, Property};

/// The most values a written `FREEBUSY`, or a zone's `RDATE`, holds; a
/// longer list is written as several properties of the same name, which a
/// reader joins.
///
/// A reader reads a line of 256 KiB by default, and a caller may set less.
/// Fifty of the longest value either list holds, a `FREEBUSY` period of two
/// moments in UTC, 33 bytes and a comma, make a line of under 2 KiB with
/// its name and parameter, which a reader held to a few KiB still reads.
/// And the most bytes read of a file, 16 MiB, then hold some ten thousand
/// such properties, far inside the 200,000 a reader reads.
pub const MOST_VALUES_OF_A_PROPERTY: usize = 50;

/// `values` as the values of properties of one name: joined by commas, at
/// most [`MOST_VALUES_OF_A_PROPERTY`] to a property, in order, and none
/// where there are none.
pub(crate) fn listed(values: &[String]) -> impl Iterator<Item = String> + '_ {
    values
        .chunks(MOST_VALUES_OF_A_PROPERTY)
        .map(|values| values.join(","))
}

/// `component` and every component it holds, as content lines.
///
/// The components are written from a list of what is left to write rather
/// than by calling itself for each it holds, so a component nested however
/// deep, which a caller may build, is written in a bounded stack.
pub(crate) fn written(component: &Component) -> Result<String, Error> {
    /// What is left to write: a component to begin, or one to end.
    enum Step<'a> {
        Begin(&'a Component),
        End(&'a str),
    }
    let mut out = String::new();
    let mut steps = vec![Step::Begin(component)];
    while let Some(step) = steps.pop() {
        match step {
            Step::Begin(component) => {
                let name = checked_name(component.name())?;
                line(&mut out, &format!("BEGIN:{name}"));
                for property in component.properties() {
                    line(&mut out, &property_line(property)?);
                }
                steps.push(Step::End(name));
                steps.extend(component.components().iter().rev().map(Step::Begin));
            }
            Step::End(name) => line(&mut out, &format!("END:{name}")),
        }
    }
    Ok(out)
}

/// Adds `text` to `out`, folded and ended.
fn line(out: &mut String, text: &str) {
    out.push_str(&fold(text));
    out.push_str("\r\n");
}

/// `name`, where it is letters, digits and `-`.
fn checked_name(name: &str) -> Result<&str, Error> {
    if is_name(name) {
        Ok(name)
    } else {
        Err(Error::whole(Kind::Name))
    }
}

/// The content line that writes `property`, before it is folded.
fn property_line(property: &Property) -> Result<String, Error> {
    let mut text = checked_name(property.name())?.to_owned();
    for param in property.params() {
        text.push(';');
        text.push_str(checked_name(param.name())?);
        text.push('=');
        let values: Vec<String> = param
            .values()
            .iter()
            .map(|value| param_written(value))
            .collect();
        text.push_str(&values.join(","));
    }
    if property.value().chars().any(control) {
        return Err(Error::whole(Kind::Control));
    }
    text.push(':');
    text.push_str(property.value());
    Ok(text)
}

#[cfg(test)]
mod tests;
