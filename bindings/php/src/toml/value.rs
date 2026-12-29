//! `Lunarlight\Toml\Value`, what it is, `ValueKind`, and how a word written
//! without quotes is spelt, `Spelt`.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, Zval};
use lunarlight_toml::MOST_DEPTH;

use crate::thrown::never_made;
use crate::{enumeration, failure};

/// What a value is, by the name every language has for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// A string.
    Text,
    /// An integer of 64 bits.
    Integer,
    /// `true` or `false`.
    Bool,
    /// An array.
    List,
    /// A table, written as a section where a header can open it.
    Table,
    /// A table written in braces wherever it is set.
    Inline,
}

// `Bool` is a type of PHP's, which `#[php_enum]` refuses as the name of a
// case.
enumeration::enumeration!(ValueKind, "Lunarlight\\Toml\\ValueKind", [
    Text = "Text": "text",
    Integer = "Integer": "integer",
    Bool = "Bool": "bool",
    List = "List": "list",
    Table = "Table": "table",
    Inline = "Inline": "inline",
]);

/// What a word written without quotes is, where it is spelt as TOML spells
/// one, by the name every language has for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spelt {
    /// `true` or `false`.
    Bool,
    /// An integer, in any base TOML writes one in.
    Integer,
    /// A float, `inf` and `nan` among them.
    Float,
    /// A date and a time with its offset.
    OffsetDateTime,
    /// A date and a time of no offset.
    LocalDateTime,
    /// A date alone.
    LocalDate,
    /// A time alone.
    LocalTime,
}

// `Bool` and `Float` are types of PHP's, which `#[php_enum]` refuses as the
// name of a case.
enumeration::enumeration!(Spelt, "Lunarlight\\Toml\\Spelt", [
    Bool = "Bool": "bool",
    Integer = "Integer": "integer",
    Float = "Float": "float",
    OffsetDateTime = "OffsetDateTime": "offset_date_time",
    LocalDateTime = "LocalDateTime": "local_date_time",
    LocalDate = "LocalDate": "local_date",
    LocalTime = "LocalTime": "local_time",
]);

impl Spelt {
    /// The case of the crate's spelling, or none for one PHP has no case
    /// for yet: the crate's spellings may grow.
    pub(super) fn of(spelt: lunarlight_toml::Spelt) -> Option<Self> {
        let cases = [
            (lunarlight_toml::Spelt::Bool, Self::Bool),
            (lunarlight_toml::Spelt::Integer, Self::Integer),
            (lunarlight_toml::Spelt::Float, Self::Float),
            (lunarlight_toml::Spelt::OffsetDateTime, Self::OffsetDateTime),
            (lunarlight_toml::Spelt::LocalDateTime, Self::LocalDateTime),
            (lunarlight_toml::Spelt::LocalDate, Self::LocalDate),
            (lunarlight_toml::Spelt::LocalTime, Self::LocalTime),
        ];
        let case = cases.into_iter().find(|(read, _)| *read == spelt);
        case.map(|(_, case)| case)
    }
}

/// A value a TOML file holds, of a type every language reads the same way:
/// a float, a date or a time has no one spelling in every language, so
/// reading one answers nothing, and a caller that sets one writes it as
/// text. It may be a credential: a dump shows its kind alone.
#[php_class]
#[php(name = "Lunarlight\\Toml\\Value")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Value(pub(super) lunarlight_toml::Value);

#[php_impl]
impl Value {
    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The string `text`.
    #[php(sensitive(text))]
    pub fn text(text: &str) -> Self {
        Self(lunarlight_toml::Value::Text(text.to_owned()))
    }

    /// The integer `integer`.
    #[php(sensitive(integer))]
    pub fn integer(integer: i64) -> Self {
        Self(lunarlight_toml::Value::Integer(integer))
    }

    /// `true` or `false`.
    pub fn bool(flag: bool) -> Self {
        Self(lunarlight_toml::Value::Bool(flag))
    }

    /// The array of `items`, each a `Value`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an item is no `Value`, and a `ValueError` where
    /// it nests past what any file may be written with (see `within`).
    #[php(sensitive(items))]
    pub fn list(items: &ZendHashTable) -> Result<Self, PhpException> {
        let items = items.values().map(|item| {
            held(item).ok_or_else(|| failure::type_error("an item is a Lunarlight\\Toml\\Value"))
        });
        within(lunarlight_toml::Value::List(
            items.collect::<Result<_, _>>()?,
        ))
    }

    /// The table of `entries`, each a list of its key and its `Value`, in
    /// that order: a section of its own where a header can open it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an entry is no such list, and a `ValueError`
    /// where it nests past what any file may be written with.
    #[php(sensitive(entries))]
    pub fn table(entries: &ZendHashTable) -> Result<Self, PhpException> {
        within(lunarlight_toml::Value::Table(entries_of(entries)?))
    }

    /// The table of `entries`, as `table()` takes them, written in braces
    /// wherever it is set.
    ///
    /// # Errors
    ///
    /// As `table()`.
    #[php(sensitive(entries))]
    pub fn inline(entries: &ZendHashTable) -> Result<Self, PhpException> {
        within(lunarlight_toml::Value::Inline(entries_of(entries)?))
    }

    /// What it is.
    #[php(getter)]
    pub fn get_kind(&self) -> ValueKind {
        match self.0 {
            lunarlight_toml::Value::Text(_) => ValueKind::Text,
            lunarlight_toml::Value::Integer(_) => ValueKind::Integer,
            lunarlight_toml::Value::Bool(_) => ValueKind::Bool,
            lunarlight_toml::Value::List(_) => ValueKind::List,
            lunarlight_toml::Value::Table(_) => ValueKind::Table,
            lunarlight_toml::Value::Inline(_) => ValueKind::Inline,
        }
    }

    /// The text of a string, and nothing for any other kind.
    pub fn said(&self) -> Option<String> {
        match &self.0 {
            lunarlight_toml::Value::Text(text) => Some(text.clone()),
            _ => None,
        }
    }

    /// The integer, and nothing for any other kind.
    pub fn number(&self) -> Option<i64> {
        match self.0 {
            lunarlight_toml::Value::Integer(integer) => Some(integer),
            _ => None,
        }
    }

    /// `true` or `false`, and nothing for any other kind.
    pub fn flag(&self) -> Option<bool> {
        match self.0 {
            lunarlight_toml::Value::Bool(flag) => Some(flag),
            _ => None,
        }
    }

    /// The items of an array, and none for any other kind.
    pub fn items(&self) -> Vec<Value> {
        match &self.0 {
            lunarlight_toml::Value::List(items) => items.iter().cloned().map(Self).collect(),
            _ => Vec::new(),
        }
    }

    /// The entries of a table, each a list of its key and its `Value`, in
    /// the order they are written, and none for any other kind.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the lists.
    pub fn entries(&self) -> Result<Vec<Vec<Zval>>, PhpException> {
        let entries: &[(String, lunarlight_toml::Value)] = match &self.0 {
            lunarlight_toml::Value::Table(entries) | lunarlight_toml::Value::Inline(entries) => {
                entries.as_slice()
            }
            _ => &[],
        };
        let entries = entries.iter().map(|(key, value)| {
            Ok(vec![
                key.clone().into_zval(false)?,
                Self(value.clone()).into_zval(false)?,
            ])
        });
        entries
            .collect::<ext_php_rs::error::Result<_>>()
            .map_err(PhpException::from)
    }

    /// Whether the two say the same: a table equal to another of the same
    /// keys in the same order, written in braces or not.
    pub fn equals(&self, other: &Value) -> bool {
        self.0 == other.0
    }
}

/// The value `item` holds, where it is a `Value`.
fn held(item: &Zval) -> Option<lunarlight_toml::Value> {
    let value = item.extract::<ClassRef<Value>>()?;
    Some(value.0.clone())
}

/// The entries of a table PHP hands over.
///
/// # Errors
///
/// A `TypeError` where an entry is no list of a key and a `Value`.
fn entries_of(
    entries: &ZendHashTable,
) -> Result<Vec<(String, lunarlight_toml::Value)>, PhpException> {
    let entries = entries.values().map(|entry| {
        entry.array().and_then(entry_of).ok_or_else(|| {
            failure::type_error("an entry is a list of a key and a Lunarlight\\Toml\\Value")
        })
    });
    entries.collect()
}

/// The key and the value of `entry`, a list of the two, or none where it is
/// another list.
fn entry_of(entry: &ZendHashTable) -> Option<(String, lunarlight_toml::Value)> {
    let key = entry.get_index(0)?.str()?;
    let value = held(entry.get_index(1)?)?;
    Some((key.to_owned(), value))
}

/// `value`, where it nests at most one level past `Toml::MOST_DEPTH`.
///
/// A value is built a level at a time, each over a copy of those within it,
/// so one deeper than any file may hold is refused as it is built, before
/// it costs time that grows with the square of its depth or uses up the
/// stack. One level past the bound is still made, for the crate to refuse
/// as `too_deep` where it is written, as it refuses it in every language.
///
/// # Errors
///
/// A `ValueError` where it nests deeper.
fn within(value: lunarlight_toml::Value) -> Result<Value, PhpException> {
    let most = MOST_DEPTH + 1;
    let past = failure::value_error(format!(
        "a value nests at most {most} lists and tables deep"
    ));
    (depth(&value) <= most).then_some(Value(value)).ok_or(past)
}

/// How many lists and tables `value` nests: none for a value of neither, and
/// one for a list or a table of no other one.
fn depth(value: &lunarlight_toml::Value) -> usize {
    match value {
        lunarlight_toml::Value::List(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        lunarlight_toml::Value::Table(entries) | lunarlight_toml::Value::Inline(entries) => {
            1 + entries
                .iter()
                .map(|(_, value)| depth(value))
                .max()
                .unwrap_or(0)
        }
        lunarlight_toml::Value::Text(_)
        | lunarlight_toml::Value::Integer(_)
        | lunarlight_toml::Value::Bool(_) => 0,
    }
}
