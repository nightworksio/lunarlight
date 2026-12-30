//! A file read into components, within its limits.
//!
//! Each content line is read as RFC 5545's grammar writes it, once its folds
//! are joined and it is known to be UTF-8:
//!
//! ```text
//! contentline = name *(";" param) ":" value
//! param       = param-name "=" param-value *("," param-value)
//! param-value = paramtext / DQUOTE *QSAFE-CHAR DQUOTE
//! ```
//!
//! A name is letters, digits and `-`. An unquoted parameter value holds no
//! `"`, `;`, `:` or `,`; a quoted one holds anything but `"`. Neither does a
//! value hold a control character but the tab. Each limit is held as the
//! file is read, so a file past one is refused before the rest of it is
//! held.

use lunarlight_lines::Place;

use crate::error::{Error, Kind};
use crate::limits::Limits;
use crate::line::{Joined, joined};
use crate::text::{control, param_read};
use crate::tree::{Component, Param, Property};

/// The name every component outside every other has.
pub(crate) const CALENDAR: &str = "VCALENDAR";

/// Whether `byte` may be in a name: a letter, a digit or `-`.
pub(crate) const fn name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}

/// Whether `name` is a name RFC 5545 writes: letters, digits and `-`, at
/// least one.
pub(crate) fn is_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(name_byte)
}

/// The components outside every other that `bytes` holds, each a
/// `VCALENDAR`, read within `limits`.
pub(crate) fn components(bytes: &[u8], limits: Limits) -> Result<Vec<Component>, Error> {
    if bytes.len() > limits.most_bytes() {
        return Err(Error::whole(Kind::TooLarge {
            most: limits.most_bytes(),
        }));
    }
    let mut tree = Tree {
        limits,
        open: Vec::new(),
        done: Vec::new(),
        components: 0,
        properties: 0,
        params: 0,
    };
    joined(bytes, limits.most_line_bytes(), |line| tree.line(line))?;
    if let Some(open) = tree.open.last() {
        return Err(Error::at(Kind::Unclosed, open.place()));
    }
    if tree.done.is_empty() {
        return Err(Error::whole(Kind::Empty));
    }
    Ok(tree.done)
}

/// The components read so far, and what has been counted.
struct Tree {
    limits: Limits,
    /// The components begun and not yet ended, the outermost first.
    open: Vec<Component>,
    /// The components outside every other that have ended.
    done: Vec<Component>,
    components: usize,
    properties: usize,
    params: usize,
}

impl Tree {
    /// Reads one content line into the tree.
    fn line(&mut self, joined: Joined) -> Result<(), Error> {
        let place = joined.place;
        let text = String::from_utf8(joined.bytes).map_err(|_| Error::on(Kind::NotText, place))?;
        let property = self.property(&text, place)?;
        match property.name() {
            "BEGIN" => self.begin(property.value(), place),
            "END" => self.end(property.value(), place),
            _ => {
                let Some(open) = self.open.last_mut() else {
                    return Err(Error::on(Kind::Outside, place));
                };
                self.properties = self.properties.saturating_add(1);
                if self.properties > self.limits.most_properties() {
                    return Err(Error::on(
                        Kind::TooManyProperties {
                            most: self.limits.most_properties(),
                        },
                        place,
                    ));
                }
                open.push_property(property);
                Ok(())
            }
        }
    }

    /// Begins the component `value` names.
    fn begin(&mut self, value: &str, place: Place) -> Result<(), Error> {
        let name = component_name(value, place)?;
        if self.open.is_empty() && name != CALENDAR {
            return Err(Error::on(Kind::NotCalendar, place));
        }
        if self.open.len() >= self.limits.most_depth() {
            return Err(Error::on(
                Kind::TooDeep {
                    most: self.limits.most_depth(),
                },
                place,
            ));
        }
        self.components = self.components.saturating_add(1);
        if self.components > self.limits.most_components() {
            return Err(Error::on(
                Kind::TooManyComponents {
                    most: self.limits.most_components(),
                },
                place,
            ));
        }
        self.open.push(Component::begun(name, place));
        Ok(())
    }

    /// Ends the component `value` names, which is the last begun.
    fn end(&mut self, value: &str, place: Place) -> Result<(), Error> {
        let name = component_name(value, place)?;
        let Some(ended) = self.open.pop().filter(|open| open.name() == name) else {
            return Err(Error::on(Kind::Mismatched, place));
        };
        match self.open.last_mut() {
            Some(parent) => parent.push_component(ended),
            None => self.done.push(ended),
        }
        Ok(())
    }

    /// The property `text` writes, its parameter values counted.
    fn property(&mut self, text: &str, place: Place) -> Result<Property, Error> {
        let syntax = || Error::on(Kind::Syntax, place);
        let mut reader = Reader { text, at: 0 };
        let name = reader.name().ok_or_else(syntax)?;
        let mut params = Vec::new();
        while reader.eat(b';') {
            let param_name = reader.name().ok_or_else(syntax)?;
            if !reader.eat(b'=') {
                return Err(syntax());
            }
            let mut values = Vec::new();
            loop {
                values.push(param_read(reader.param_value().ok_or_else(syntax)?));
                self.params = self.params.saturating_add(1);
                if self.params > self.limits.most_params() {
                    return Err(Error::on(
                        Kind::TooManyParams {
                            most: self.limits.most_params(),
                        },
                        place,
                    ));
                }
                if !reader.eat(b',') {
                    break;
                }
            }
            params.push(Param::new(param_name, values));
        }
        if !reader.eat(b':') {
            return Err(syntax());
        }
        let value = reader.rest();
        if value.chars().any(control) {
            return Err(syntax());
        }
        Ok(Property::read(
            name.to_ascii_uppercase(),
            params,
            value.to_owned(),
            place,
        ))
    }
}

/// The name of the component a `BEGIN` or an `END` names, in upper case.
/// Blanks around it are passed over, as a writer that leaves one after it
/// means nothing by it.
fn component_name(value: &str, place: Place) -> Result<String, Error> {
    let name = value.trim_matches([' ', '\t']);
    if is_name(name) {
        Ok(name.to_ascii_uppercase())
    } else {
        Err(Error::on(Kind::Syntax, place))
    }
}

/// A content line read from the left.
struct Reader<'a> {
    text: &'a str,
    /// The byte the next part starts at.
    at: usize,
}

impl<'a> Reader<'a> {
    /// What is left of the line.
    fn rest(&self) -> &'a str {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// Takes `byte` where it is next.
    fn eat(&mut self, byte: u8) -> bool {
        let next = self.rest().as_bytes().first() == Some(&byte);
        if next {
            // `byte` is ASCII, one byte of the text.
            self.at = self.at.saturating_add(1);
        }
        next
    }

    /// Takes a name, letters, digits and `-`, at least one.
    fn name(&mut self) -> Option<&'a str> {
        let rest = self.rest();
        let length = rest.bytes().take_while(|byte| name_byte(*byte)).count();
        let name = rest.get(..length).filter(|name| !name.is_empty())?;
        self.at = self.at.saturating_add(length);
        Some(name)
    }

    /// Takes a parameter's value, quoted or not, without its quotes.
    fn param_value(&mut self) -> Option<&'a str> {
        let rest = self.rest();
        let (value, taken) = if let Some(quoted) = rest.strip_prefix('"') {
            let end = quoted.find('"')?;
            // The quote before and the quote after, each one byte.
            (quoted.get(..end)?, end.saturating_add(2))
        } else {
            let end = rest.find([';', ':', ',', '"']).unwrap_or(rest.len());
            if rest.get(end..)?.starts_with('"') {
                return None;
            }
            (rest.get(..end)?, end)
        };
        if value.chars().any(control) {
            return None;
        }
        self.at = self.at.saturating_add(taken);
        Some(value)
    }
}

#[cfg(test)]
mod tests;
