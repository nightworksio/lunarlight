//! A value held to a schema, and every place it is off.
//!
//! The first place a value is off says that it is refused. Whoever mends
//! the value, a person at a form or a client's author, is helped by every
//! place at once, each named as the value names it, by its JSON Pointer.
//!
//! The value is walked from its root, each part of it held to the schemas
//! that apply there, in the order a check applies them. A place is off by
//! the first keyword it does not meet of those that speak of the value
//! itself, and a member that has to be there and is not is a place of its
//! own, so each place is named once, with one reason. A keyword that counts
//! how many of its schemas a value meets, `anyOf`, `oneOf`, `not` and
//! `contains`, answers as itself, at the value it is asked of.
//!
//! Where a part of the value is, is held on the way down as a link to the
//! part it is in, and written as a pointer only once a place is off, the
//! bytes written spent as work. So a value that is deep or wide and meets
//! its schema costs no pointer, and one that is off everywhere is cut by
//! the count asked for or by the work, whichever it reaches first.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_json::Pointer;

use super::{Failure, Found, Outcome, Run, off, sized};
use crate::compile::{Compiled, Keywords, Schema};
use crate::error::Error;
use crate::value::{Json, Member, Value};

/// A place of a value that is off its schema: where it is in the value, as
/// a JSON Pointer, and the keyword it does not meet there.
///
/// The failure names the value by its bytes alone. The pointer is made of
/// the value's own keys, which are whoever wrote the value's to choose and
/// may be theirs to keep, so it is read with [`Unmet::pointer`] alone:
/// neither [`Display`](fmt::Display) nor [`Debug`](fmt::Debug) writes it.
#[derive(Clone, PartialEq, Eq)]
pub struct Unmet {
    pointer: String,
    failure: Failure,
}

impl Unmet {
    /// The JSON Pointer of the place in the value checked, as RFC 6901
    /// writes one: empty for the value itself, `/items/0/name` for a
    /// member within it. A member that has to be there and is not is named
    /// by the pointer it would have.
    ///
    /// It holds the value's own keys. It is what whoever sent the value is
    /// answered with, and is not for a log.
    #[must_use]
    pub fn pointer(&self) -> &str {
        &self.pointer
    }

    /// The keyword the place does not meet, where it is in the schema, and
    /// the bytes of the value that do not meet it: those of the object
    /// that lacks it, for a member that is not there.
    #[must_use]
    pub const fn failure(&self) -> &Failure {
        &self.failure
    }
}

/// The failure alone, as [`Failure`] writes itself: the pointer holds the
/// value's own keys, which a log line is not to hold.
impl fmt::Display for Unmet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.failure.fmt(f)
    }
}

/// How long its pointer is, and its failure: never the pointer's text.
impl fmt::Debug for Unmet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unmet")
            .field("pointer_bytes", &self.pointer.len())
            .field("failure", &self.failure)
            .finish()
    }
}

/// Where a part of the value is: the part it is in, and its key or its
/// index there. It borrows the way down, so a step into the value writes
/// nothing.
#[derive(Clone, Copy)]
enum Place<'a> {
    /// The value itself.
    Root,
    /// The member of this key of the object there.
    Key(&'a Place<'a>, &'a str),
    /// The item of this index of the array there.
    Index(&'a Place<'a>, usize),
}

impl Place<'_> {
    /// It as a JSON Pointer, from the value itself down.
    fn pointer(&self) -> Pointer {
        match self {
            Self::Root => Pointer::root(),
            Self::Key(within, key) => within.pointer().child(*key),
            Self::Index(within, index) => within.pointer().child(index.to_string()),
        }
    }
}

/// Every place a value is off its schema, up to as many as were asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Every {
    places: Vec<Unmet>,
    cut: bool,
}

impl Every {
    /// The places, in the order the check finds them: a value before its
    /// parts, the members a schema names in the order it names them, any
    /// other member and each item in the order the value writes them.
    #[must_use]
    pub fn places(&self) -> &[Unmet] {
        &self.places
    }

    /// Whether the value is off at a place more than were asked for, which
    /// the check stopped at.
    #[must_use]
    pub const fn is_cut(&self) -> bool {
        self.cut
    }

    /// Whether the value meets the schema: it is off at no place.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.places.is_empty() && !self.cut
    }
}

/// Why a walk stops before the whole value is walked.
enum Stop {
    /// A place more than were asked for is off.
    Full,
    /// The check could not be finished.
    Failed(Error),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

/// What walking a part of the value answers: nothing, or why it stopped.
type Walked = Result<(), Stop>;

impl Schema {
    /// `text` read as JSON and held to the schema, within the limits it was
    /// read within: every place it is off, at most `most` of them, each
    /// with the first keyword it does not meet there.
    ///
    /// Where [`Schema::check`] answers `None`, this answers no place, and
    /// where it answers a failure, this answers one place at least. The
    /// check stops at the first place past `most`, and says that it did,
    /// so a value written to be off everywhere costs no more than `most`
    /// places.
    ///
    /// # Errors
    ///
    /// As [`Schema::check`] says.
    pub fn check_every(&self, text: &str, most: usize) -> Result<Every, Error> {
        let value = self.value(text)?;
        let mut walk = Walk {
            run: Run {
                schema: self,
                work: 0,
            },
            most,
            found: Vec::new(),
            noted: BTreeSet::new(),
        };
        let cut = match walk.gather(self.entry, &value, &Place::Root, 1) {
            Ok(()) => false,
            Err(Stop::Full) => true,
            Err(Stop::Failed(error)) => return Err(error),
        };
        let places = walk.found.into_iter().map(|(pointer, found)| Unmet {
            pointer,
            failure: self.failure(found),
        });
        Ok(Every {
            places: places.collect(),
            cut,
        })
    }
}

/// One walk of a value, and the places found off so far.
struct Walk<'s> {
    run: Run<'s>,
    most: usize,
    /// Each place and why it is off, in the order they were found.
    found: Vec<(String, Found)>,
    /// The pointer of each place found, to tell one found already.
    noted: BTreeSet<String>,
}

impl Walk<'_> {
    /// Keeps `found` as why `place` is off, unless the place has a reason
    /// already. The pointer of the place is written here and nowhere
    /// before, and its bytes are spent as work, whether or not it is kept.
    ///
    /// # Errors
    ///
    /// [`Stop::Full`] where it would be a place more than were asked for,
    /// and the limit of work where the pointer's bytes pass it.
    fn note(&mut self, place: &Place<'_>, found: Found) -> Walked {
        let pointer = place.pointer().to_string();
        self.run
            .spend(u64::try_from(pointer.len()).unwrap_or(u64::MAX))?;
        if self.noted.contains(&pointer) {
            return Ok(());
        }
        if self.found.len() >= self.most {
            return Err(Stop::Full);
        }
        self.noted.insert(pointer.clone());
        self.found.push((pointer, found));
        Ok(())
    }

    /// The schema `id` applied to `value`, which is at `place`, `depth`
    /// schemas deep: what it refers to, then the value itself, then its
    /// parts, then what `allOf` and `if` hold it to.
    fn gather(&mut self, id: usize, value: &Json, place: &Place<'_>, depth: usize) -> Walked {
        self.run.spend(1)?;
        if depth > self.run.schema.limits.most_nesting() {
            return Err(Error::unfinished(self.run.schema.limits.too_deep()).into());
        }
        let schema = self.run.schema;
        let keywords = match schema.compiled.get(id) {
            Some(Compiled::Keywords(keywords)) => keywords,
            Some(Compiled::Bool(false)) => return self.note(place, off(id, "false", value)),
            _ => return Ok(()),
        };
        let deeper = depth.saturating_add(1);
        if let Some(reference) = keywords.reference {
            self.gather(reference, value, place, deeper)?;
        }
        if let Some(found) = self.run.own(id, keywords, value, deeper)? {
            self.note(place, found)?;
        }
        match &value.value {
            Value::Array(items) => self.items(keywords, items, place, deeper)?,
            Value::Object(members) => {
                self.lacking(id, keywords, value, place)?;
                self.members(keywords, &members.list, value, place, deeper)?;
            }
            Value::Null | Value::Bool(_) | Value::Number(..) | Value::String(_) => {}
        }
        for schema in &keywords.all_of {
            self.gather(*schema, value, place, deeper)?;
        }
        if let Some(branch) = self.run.branch(keywords, value, deeper)? {
            self.gather(branch, value, place, deeper)?;
        }
        Ok(())
    }

    /// Each item of an array at `place`, held to the schema of its place
    /// in `prefixItems`, or past them to `items`.
    fn items(
        &mut self,
        keywords: &Keywords,
        items: &[Json],
        place: &Place<'_>,
        deeper: usize,
    ) -> Walked {
        let prefix = keywords.prefix_items.iter().copied().map(Some);
        let schemas = prefix.chain(std::iter::repeat(keywords.items));
        for (at, (item, schema)) in items.iter().zip(schemas).enumerate() {
            if let Some(schema) = schema {
                let within = Place::Index(place, at);
                self.gather(schema, item, &within, deeper)?;
            }
        }
        Ok(())
    }

    /// The members the object `value` at `place` has to have and has
    /// not, each a place of its own: one `required` names, and one
    /// `dependentRequired` names for a member that is there.
    fn lacking(
        &mut self,
        id: usize,
        keywords: &Keywords,
        value: &Json,
        place: &Place<'_>,
    ) -> Walked {
        for name in &keywords.required {
            if self.run.member(value, name)?.is_none() {
                let lacked = Place::Key(place, name);
                self.note(&lacked, off(id, "required", value))?;
            }
        }
        for (name, needs) in &keywords.dependent_required {
            if self.run.member(value, name)?.is_some() {
                for need in needs {
                    if self.run.member(value, need)?.is_none() {
                        let lacked = Place::Key(place, need);
                        self.note(&lacked, off(id, "dependentRequired", value))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The members of the object `value` at `place`, each held to what
    /// applies to it: `properties`, `patternProperties`,
    /// `additionalProperties` and, for its key, `propertyNames`; then the
    /// object to each of `dependentSchemas` whose member it has.
    fn members(
        &mut self,
        keywords: &Keywords,
        members: &[Member],
        value: &Json,
        place: &Place<'_>,
        deeper: usize,
    ) -> Walked {
        for (name, schema) in &keywords.properties {
            if let Some(member) = self.run.member(value, name)? {
                let within = Place::Key(place, name);
                self.gather(*schema, member, &within, deeper)?;
            }
        }
        for member in members {
            let within = Place::Key(place, member.key.as_str());
            for (pattern, schema) in &keywords.pattern_properties {
                if self.run.search(pattern, &member.key)? {
                    self.gather(*schema, &member.value, &within, deeper)?;
                }
            }
        }
        if let Some(schema) = keywords.additional_properties {
            for member in members {
                // Looked up among the names at once, and spent as a lookup.
                self.run.spend(member.key.cost())?;
                let named = keywords.named.contains(member.key.as_str())
                    || self.run.patterned(keywords, &member.key)?;
                if !named {
                    let within = Place::Key(place, member.key.as_str());
                    self.gather(schema, &member.value, &within, deeper)?;
                }
            }
        }
        if let Some(schema) = keywords.property_names {
            for member in members {
                let key = Json {
                    span: member.key_span.clone(),
                    value: Value::String(member.key.clone()),
                };
                if let Some(found) = self.run.apply(schema, &key, deeper)? {
                    let within = Place::Key(place, member.key.as_str());
                    self.note(&within, found)?;
                }
            }
        }
        for (name, schema) in &keywords.dependent_schemas {
            if self.run.member(value, name)?.is_some() {
                self.gather(*schema, value, place, deeper)?;
            }
        }
        Ok(())
    }
}

impl Run<'_> {
    /// The first keyword of the schema `id` that `value` itself does not
    /// meet, of those that speak of the value and not of a part of it:
    /// `type`, `const` and `enum`, those of its kind, a number's, a
    /// string's, an array's count and `contains`, an object's count, then
    /// `anyOf`, `oneOf` and `not`, and `format` where it asserts.
    fn own(&mut self, id: usize, keywords: &Keywords, value: &Json, deeper: usize) -> Outcome {
        if let Some(found) = self.asserted(id, keywords, value)? {
            return Ok(Some(found));
        }
        let found = match &value.value {
            Value::Number(number, _) => self.numbered(id, keywords, number, value)?,
            Value::String(text) => self.stringed(id, keywords, text, value)?,
            Value::Array(items) => match self.counted(id, keywords, items, value)? {
                Some(found) => Some(found),
                None => self.holding(id, keywords, items, value, deeper)?,
            },
            Value::Object(members) => sized(id, keywords, &members.list, value),
            Value::Null | Value::Bool(_) => None,
        };
        if found.is_some() {
            return Ok(found);
        }
        if let Some(found) = self.counting(id, keywords, value, deeper)? {
            return Ok(Some(found));
        }
        self.formatted(id, keywords, value)
    }
}

#[cfg(test)]
mod tests;
