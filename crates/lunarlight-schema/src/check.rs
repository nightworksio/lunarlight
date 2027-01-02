//! A value held to a schema, and the first place it is off.
//!
//! The keywords of a schema are applied in one order, the order of
//! [`KEYWORDS`](crate::KEYWORDS), and the members and items of a value in
//! the order they are written, so the place a value is first off is the
//! same in every language. A keyword that applies schemas to parts of the
//! value, or to the value itself, answers with the place found within
//! them; one that counts how many of its schemas a value meets, `anyOf`,
//! `oneOf`, `not` and `contains`, answers as itself.

use std::cmp::Ordering;
use std::fmt;
use std::ops::Range;

use lunarlight_json::{Options, Pointer, parse};

use crate::compile::{Compiled, Keywords, Schema};
use crate::error::{Error, Kind};
use crate::number::Decimal;
use crate::regex::Regex;
use crate::value::{Json, Member, Text, Value, characters, equal};

/// Where a value is off its schema: the keyword it does not meet, the
/// keyword's place in the schema, and the bytes of the value that do not
/// meet it.
///
/// It names the value by its bytes alone, so a value that holds a
/// credential can be logged by where it failed without the credential.
#[derive(Clone, PartialEq, Eq)]
pub struct Failure {
    document: String,
    at: String,
    keyword: &'static str,
    span: Range<usize>,
}

impl Failure {
    /// The name of the document the keyword is in, as the caller gave it.
    #[must_use]
    pub fn document(&self) -> &str {
        &self.document
    }

    /// The JSON Pointer of the keyword in its document, or of the schema
    /// itself where it is `false`.
    #[must_use]
    pub fn at(&self) -> &str {
        &self.at
    }

    /// The keyword the value does not meet, or `false` for the schema that
    /// no value meets.
    #[must_use]
    pub const fn keyword(&self) -> &'static str {
        self.keyword
    }

    /// The bytes of the value checked that do not meet it: a member's
    /// value, an item, or, for `propertyNames`, a key.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the value at bytes {}..{} does not meet `{}` at {:?} in {:?}",
            self.span.start, self.span.end, self.keyword, self.at, self.document
        )
    }
}

/// As [`Display`](fmt::Display) writes it: places, and nothing of the
/// value.
impl fmt::Debug for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Failure")
            .field("document", &self.document)
            .field("at", &self.at)
            .field("keyword", &self.keyword)
            .field("span", &self.span)
            .finish()
    }
}

/// Where a value was found off, before its place is written out.
struct Found {
    id: usize,
    keyword: &'static str,
    span: Range<usize>,
}

/// What applying a schema answers: the place it is off, if it is.
type Outcome = Result<Option<Found>, Error>;

/// Whether a number that compares so to a bound passes it.
type Passes = fn(Ordering) -> bool;

impl Schema {
    /// `text` read as JSON and held to the schema, within the limits it was
    /// read within. `None` where it meets it, and otherwise the first place
    /// it does not.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Json`] where `text` is not JSON,
    /// [`Kind::TooLarge`] and [`Kind::TooDeep`] where it is past the bytes
    /// or the depth of the limits, [`Kind::TooDeep`] where the check applies
    /// more schemas within each other than they take, and [`Kind::TooMuch`]
    /// where it does more work.
    pub fn check(&self, text: &str) -> Result<Option<Failure>, Error> {
        let value = self.value(text)?;
        let mut run = Run {
            schema: self,
            work: 0,
        };
        Ok(run
            .apply(self.entry, &value, 1)?
            .map(|found| self.failure(found)))
    }

    /// The value `text` is, read as JSON within the limits.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Json`] where it is not JSON, and
    /// [`Kind::TooLarge`] or [`Kind::TooDeep`] where it is past them.
    fn value(&self, text: &str) -> Result<Json, Error> {
        let options = Options::new().limits(self.limits.json());
        let document = parse(text, &options).map_err(|error| Error::json(None, &error))?;
        Ok(Json::of(document.root()))
    }

    /// `found`, with its place written out.
    fn failure(&self, found: Found) -> Failure {
        let (document, at) = self
            .places
            .get(found.id)
            .map_or((0, Pointer::root()), |(document, at)| {
                (*document, at.clone())
            });
        let at = if found.keyword == "false" {
            at
        } else {
            at.child(found.keyword)
        };
        Failure {
            document: self.documents.get(document).cloned().unwrap_or_default(),
            at: at.to_string(),
            keyword: found.keyword,
            span: found.span,
        }
    }
}

/// One check, and the work it has done.
struct Run<'s> {
    schema: &'s Schema,
    work: u64,
}

/// Off at the schema `id`, by `keyword`, at `value`.
fn off(id: usize, keyword: &'static str, value: &Json) -> Found {
    Found {
        id,
        keyword,
        span: value.span.clone(),
    }
}

/// Whether `value` is of one of the types of `set`.
fn typed(set: u8, value: &Json) -> bool {
    let bit = match &value.value {
        Value::Null => 1,
        Value::Bool(_) => 2,
        Value::Object(_) => 4,
        Value::Array(_) => 8,
        Value::Number(number, _) => {
            return set & 16 != 0 || (set & 64 != 0 && number.is_integer());
        }
        Value::String(_) => 32,
    };
    set & bit != 0
}

impl Run<'_> {
    /// `cost` more work done, refused past the limit.
    fn spend(&mut self, cost: u64) -> Result<(), Error> {
        self.work = self.work.saturating_add(cost);
        if self.work > self.schema.limits.most_work() {
            let limit = self.schema.limits.most_work();
            return Err(Error::unfinished(Kind::TooMuch { most: limit }));
        }
        Ok(())
    }

    /// Whether `regex` is found in `text`, its cost spent first: its cost
    /// for each character and one.
    fn search(&mut self, regex: &Regex, text: &Text) -> Result<bool, Error> {
        let cost = u64::try_from(regex.cost()).unwrap_or(u64::MAX);
        self.spend(text.characters().saturating_add(1).saturating_mul(cost))?;
        Ok(regex.search(text.as_str()))
    }

    /// The member of `value` with `key`, the key's characters spent for
    /// looking it up, at least one. A name of the schema is counted here,
    /// and what counting it costs is no more than what is then spent.
    fn member<'v>(&mut self, value: &'v Json, key: &str) -> Result<Option<&'v Json>, Error> {
        self.spend(characters(key).max(1))?;
        Ok(value.member(key))
    }

    /// Whether `one` and `other` are equal, what comparing each pair of
    /// values and finding each member costs spent as work.
    fn equal(&mut self, one: &Json, other: &Json) -> Result<bool, Error> {
        equal(one, other, &mut |cost| self.spend(cost))
    }

    /// The schema `id` applied to `value`, `depth` schemas deep.
    fn apply(&mut self, id: usize, value: &Json, depth: usize) -> Outcome {
        self.spend(1)?;
        if depth > self.schema.limits.most_nesting() {
            return Err(Error::unfinished(self.schema.limits.too_deep()));
        }
        let schema = self.schema;
        let keywords = match schema.compiled.get(id) {
            Some(Compiled::Keywords(keywords)) => keywords,
            Some(Compiled::Bool(false)) => return Ok(Some(off(id, "false", value))),
            _ => return Ok(None),
        };
        let deeper = depth.saturating_add(1);
        if let Some(reference) = keywords.reference
            && let Some(found) = self.apply(reference, value, deeper)?
        {
            return Ok(Some(found));
        }
        if let Some(found) = self.asserted(id, keywords, value)? {
            return Ok(Some(found));
        }
        let found = match &value.value {
            Value::Number(number, _) => self.numbered(id, keywords, number, value)?,
            Value::String(text) => self.stringed(id, keywords, text, value)?,
            Value::Array(items) => self.listed(id, keywords, items, value, deeper)?,
            Value::Object(members) => self.membered(id, keywords, &members.list, value, deeper)?,
            Value::Null | Value::Bool(_) => None,
        };
        if found.is_some() {
            return Ok(found);
        }
        if let Some(found) = self.combined(id, keywords, value, deeper)? {
            return Ok(Some(found));
        }
        self.formatted(id, keywords, value)
    }

    /// `format`, where the schema asserts it: a string not of the format
    /// it names, where that is one of the formats asserted. It is applied
    /// last, as it comes last of the keywords, and each character of the
    /// string is a work, as each is read once.
    fn formatted(&mut self, id: usize, keywords: &Keywords, value: &Json) -> Outcome {
        let (Some(format), Value::String(text)) = (&keywords.format, &value.value) else {
            return Ok(None);
        };
        if !self.schema.formats {
            return Ok(None);
        }
        self.spend(text.characters().saturating_add(1))?;
        let pattern = self.schema.limits.most_pattern();
        Ok(match crate::format::holds(format, text.as_str(), pattern) {
            Some(false) => Some(off(id, "format", value)),
            _ => None,
        })
    }

    /// `type`, `const` and `enum`.
    fn asserted(&mut self, id: usize, keywords: &Keywords, value: &Json) -> Outcome {
        if let Some(set) = keywords.types
            && !typed(set, value)
        {
            return Ok(Some(off(id, "type", value)));
        }
        if let Some(constant) = &keywords.constant
            && !self.equal(constant, value)?
        {
            return Ok(Some(off(id, "const", value)));
        }
        if let Some(values) = &keywords.enumeration {
            let met = if let Value::String(text) = &value.value {
                // A string equals no value but a string, so it is looked up
                // among the strings of the `enum` at once, as one pair
                // compared, and spent as its characters: a value of many
                // strings held to an `enum` of many is checked in time that
                // grows with the log of how many it lists, and not with how
                // many.
                self.spend(text.cost())?;
                keywords.strings.contains(text.as_str())
            } else {
                let mut any = false;
                for one in values {
                    if self.equal(one, value)? {
                        any = true;
                        break;
                    }
                }
                any
            };
            if !met {
                return Ok(Some(off(id, "enum", value)));
            }
        }
        Ok(None)
    }

    /// The keywords of a string: its length in characters, counted as it
    /// was read, and `pattern`.
    fn stringed(
        &mut self,
        id: usize,
        keywords: &Keywords,
        text: &Text,
        value: &Json,
    ) -> Result<Option<Found>, Error> {
        let length = text.characters();
        if keywords.max_length.is_some_and(|most| length > most) {
            return Ok(Some(off(id, "maxLength", value)));
        }
        if keywords.min_length.is_some_and(|least| length < least) {
            return Ok(Some(off(id, "minLength", value)));
        }
        if let Some(pattern) = &keywords.pattern
            && !self.search(pattern, text)?
        {
            return Ok(Some(off(id, "pattern", value)));
        }
        Ok(None)
    }

    /// The keywords of an array.
    fn listed(
        &mut self,
        id: usize,
        keywords: &Keywords,
        items: &[Json],
        value: &Json,
        deeper: usize,
    ) -> Outcome {
        if let Some(found) = self.counted(id, keywords, items, value)? {
            return Ok(Some(found));
        }
        if let Some(found) = self.each_item(keywords, items, deeper)? {
            return Ok(Some(found));
        }
        self.holding(id, keywords, items, value, deeper)
    }

    /// How many items an array has, and whether any is there twice.
    fn counted(&mut self, id: usize, keywords: &Keywords, items: &[Json], value: &Json) -> Outcome {
        let length = u64::try_from(items.len()).unwrap_or(u64::MAX);
        if keywords.max_items.is_some_and(|most| length > most) {
            return Ok(Some(off(id, "maxItems", value)));
        }
        if keywords.min_items.is_some_and(|least| length < least) {
            return Ok(Some(off(id, "minItems", value)));
        }
        if keywords.unique_items && self.repeats(items)? {
            return Ok(Some(off(id, "uniqueItems", value)));
        }
        Ok(None)
    }

    /// `contains`, where the schema has one, with how many items it asks
    /// to meet it at least and at most.
    fn holding(
        &mut self,
        id: usize,
        keywords: &Keywords,
        items: &[Json],
        value: &Json,
        deeper: usize,
    ) -> Outcome {
        match keywords.contains {
            Some(schema) => self.contained(id, schema, keywords, items, value, deeper),
            None => Ok(None),
        }
    }

    /// Whether two of `items` are equal, which `uniqueItems` refuses.
    fn repeats(&mut self, items: &[Json]) -> Result<bool, Error> {
        for (at, one) in items.iter().enumerate() {
            for other in items.iter().skip(at.saturating_add(1)) {
                if self.equal(one, other)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// `prefixItems` over the items at their places, then `items` over
    /// those past them.
    fn each_item(&mut self, keywords: &Keywords, items: &[Json], deeper: usize) -> Outcome {
        for (schema, item) in keywords.prefix_items.iter().zip(items) {
            if let Some(found) = self.apply(*schema, item, deeper)? {
                return Ok(Some(found));
            }
        }
        if let Some(schema) = keywords.items {
            for item in items.iter().skip(keywords.prefix_items.len()) {
                if let Some(found) = self.apply(schema, item, deeper)? {
                    return Ok(Some(found));
                }
            }
        }
        Ok(None)
    }

    /// `contains`, which `schema` is, with `minContains` and
    /// `maxContains`: how many of `items` it holds is held to them, and
    /// with no `minContains`, at least one must be.
    fn contained(
        &mut self,
        id: usize,
        schema: usize,
        keywords: &Keywords,
        items: &[Json],
        value: &Json,
        deeper: usize,
    ) -> Outcome {
        let mut count: u64 = 0;
        for item in items {
            if self.apply(schema, item, deeper)?.is_none() {
                count = count.saturating_add(1);
            }
        }
        let least = keywords.min_contains.unwrap_or(1);
        if count < least {
            let keyword = if keywords.min_contains.is_some() {
                "minContains"
            } else {
                "contains"
            };
            return Ok(Some(off(id, keyword, value)));
        }
        if keywords.max_contains.is_some_and(|most| count > most) {
            return Ok(Some(off(id, "maxContains", value)));
        }
        Ok(None)
    }

    /// The keywords of an object.
    fn membered(
        &mut self,
        id: usize,
        keywords: &Keywords,
        members: &[Member],
        value: &Json,
        deeper: usize,
    ) -> Outcome {
        if let Some(found) = sized(id, keywords, members, value) {
            return Ok(Some(found));
        }
        if let Some(keyword) = self.missing(keywords, value)? {
            return Ok(Some(off(id, keyword, value)));
        }
        if let Some(found) = self.each_member(keywords, members, value, deeper)? {
            return Ok(Some(found));
        }
        if let Some(schema) = keywords.additional_properties
            && let Some(found) = self.additional(schema, keywords, members, deeper)?
        {
            return Ok(Some(found));
        }
        if let Some(schema) = keywords.property_names
            && let Some(found) = self.each_name(schema, members, deeper)?
        {
            return Ok(Some(found));
        }
        for (name, schema) in &keywords.dependent_schemas {
            if self.member(value, name)?.is_some()
                && let Some(found) = self.apply(*schema, value, deeper)?
            {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The keyword a member `value` lacks refuses it by: `required`, or
    /// `dependentRequired` for a member another that is there needs.
    fn missing(
        &mut self,
        keywords: &Keywords,
        value: &Json,
    ) -> Result<Option<&'static str>, Error> {
        for name in &keywords.required {
            if self.member(value, name)?.is_none() {
                return Ok(Some("required"));
            }
        }
        for (name, needs) in &keywords.dependent_required {
            if self.member(value, name)?.is_none() {
                continue;
            }
            for need in needs {
                if self.member(value, need)?.is_none() {
                    return Ok(Some("dependentRequired"));
                }
            }
        }
        Ok(None)
    }

    /// `properties` over the members they name, then `patternProperties`
    /// over each member whose name a pattern finds.
    fn each_member(
        &mut self,
        keywords: &Keywords,
        members: &[Member],
        value: &Json,
        deeper: usize,
    ) -> Outcome {
        for (name, schema) in &keywords.properties {
            if let Some(member) = self.member(value, name)?
                && let Some(found) = self.apply(*schema, member, deeper)?
            {
                return Ok(Some(found));
            }
        }
        for member in members {
            for (pattern, schema) in &keywords.pattern_properties {
                if self.search(pattern, &member.key)?
                    && let Some(found) = self.apply(*schema, &member.value, deeper)?
                {
                    return Ok(Some(found));
                }
            }
        }
        Ok(None)
    }

    /// `additionalProperties`, which `schema` is, over each member that
    /// neither `properties` names nor a pattern of `patternProperties`
    /// finds.
    fn additional(
        &mut self,
        schema: usize,
        keywords: &Keywords,
        members: &[Member],
        deeper: usize,
    ) -> Outcome {
        for member in members {
            // Looked up among the names at once, and spent as a lookup.
            self.spend(member.key.cost())?;
            if keywords.named.contains(member.key.as_str())
                || self.patterned(keywords, &member.key)?
            {
                continue;
            }
            if let Some(found) = self.apply(schema, &member.value, deeper)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// Whether a pattern of `patternProperties` finds `key`, searched in
    /// turn until one does.
    fn patterned(&mut self, keywords: &Keywords, key: &Text) -> Result<bool, Error> {
        for (pattern, _) in &keywords.pattern_properties {
            if self.search(pattern, key)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `propertyNames`, which `schema` is, over each member's name as a
    /// string where the name is written. The name's text is shared, not
    /// copied, so a long key costs no more here than the schema spends.
    fn each_name(&mut self, schema: usize, members: &[Member], deeper: usize) -> Outcome {
        for member in members {
            let key = Json {
                span: member.key_span.clone(),
                value: Value::String(member.key.clone()),
            };
            if let Some(found) = self.apply(schema, &key, deeper)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The keywords of a number. Each one asked spends the number's
    /// significant digits, at least one, as dividing it or comparing it
    /// reads each of them.
    fn numbered(
        &mut self,
        id: usize,
        keywords: &Keywords,
        number: &Decimal,
        value: &Json,
    ) -> Outcome {
        let cost = number.cost();
        if let Some(divisor) = &keywords.multiple_of {
            self.spend(cost)?;
            if !number.is_multiple_of(divisor) {
                return Ok(Some(off(id, "multipleOf", value)));
            }
        }
        let bounds: [(_, _, Passes); 4] = [
            ("maximum", keywords.maximum.as_ref(), Ordering::is_gt),
            (
                "exclusiveMaximum",
                keywords.exclusive_maximum.as_ref(),
                Ordering::is_ge,
            ),
            ("minimum", keywords.minimum.as_ref(), Ordering::is_lt),
            (
                "exclusiveMinimum",
                keywords.exclusive_minimum.as_ref(),
                Ordering::is_le,
            ),
        ];
        for (keyword, bound, passes) in bounds {
            if let Some(bound) = bound {
                self.spend(cost)?;
                if passes(number.compare(bound)) {
                    return Ok(Some(off(id, keyword, value)));
                }
            }
        }
        Ok(None)
    }

    /// `allOf`, `anyOf`, `oneOf`, `not`, and `if` with `then` and `else`.
    fn combined(&mut self, id: usize, keywords: &Keywords, value: &Json, deeper: usize) -> Outcome {
        for schema in &keywords.all_of {
            if let Some(found) = self.apply(*schema, value, deeper)? {
                return Ok(Some(found));
            }
        }
        if let Some(found) = self.counting(id, keywords, value, deeper)? {
            return Ok(Some(found));
        }
        match self.branch(keywords, value, deeper)? {
            Some(branch) => self.apply(branch, value, deeper),
            None => Ok(None),
        }
    }

    /// `anyOf`, `oneOf` and `not`, which count how many of their schemas a
    /// value meets and so answer as themselves.
    fn counting(&mut self, id: usize, keywords: &Keywords, value: &Json, deeper: usize) -> Outcome {
        if !keywords.any_of.is_empty() && !self.any_holds(&keywords.any_of, value, deeper)? {
            return Ok(Some(off(id, "anyOf", value)));
        }
        if !keywords.one_of.is_empty() && !self.one_holds(&keywords.one_of, value, deeper)? {
            return Ok(Some(off(id, "oneOf", value)));
        }
        if let Some(schema) = keywords.not
            && self.apply(schema, value, deeper)?.is_none()
        {
            return Ok(Some(off(id, "not", value)));
        }
        Ok(None)
    }

    /// The schema `value` is held to by `if`, where the schema has one:
    /// `then` where it meets the condition and `else` where it does not,
    /// and none where the one it would be held to is not written.
    fn branch(
        &mut self,
        keywords: &Keywords,
        value: &Json,
        deeper: usize,
    ) -> Result<Option<usize>, Error> {
        let Some(condition) = keywords.when else {
            return Ok(None);
        };
        Ok(if self.apply(condition, value, deeper)?.is_none() {
            keywords.then
        } else {
            keywords.otherwise
        })
    }

    /// Whether one of `schemas` holds `value`, tried in turn until one
    /// does.
    fn any_holds(&mut self, schemas: &[usize], value: &Json, deeper: usize) -> Result<bool, Error> {
        for schema in schemas {
            if self.apply(*schema, value, deeper)?.is_none() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether exactly one of `schemas` holds `value`: tried in turn until
    /// a second does, which settles it.
    fn one_holds(&mut self, schemas: &[usize], value: &Json, deeper: usize) -> Result<bool, Error> {
        let mut met = false;
        for schema in schemas {
            if self.apply(*schema, value, deeper)?.is_none() {
                if met {
                    return Ok(false);
                }
                met = true;
            }
        }
        Ok(met)
    }
}

/// How many members an object has.
fn sized(id: usize, keywords: &Keywords, members: &[Member], value: &Json) -> Option<Found> {
    let length = u64::try_from(members.len()).unwrap_or(u64::MAX);
    if keywords.max_properties.is_some_and(|most| length > most) {
        return Some(off(id, "maxProperties", value));
    }
    if keywords.min_properties.is_some_and(|least| length < least) {
        return Some(off(id, "minProperties", value));
    }
    None
}

mod every;

pub use every::{Every, Unmet};

#[cfg(test)]
mod tests;
