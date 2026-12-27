//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A schema says what the values of a type of the application are.
pub(crate) const fn kind_conflict() -> Message<'static> {
    Message::plain("typed.kind.conflict", "two types of one name have two schemas")
}

/// A schema says what the values of a type of the application are. A format is a word it says of a value, such as `email`.
pub(crate) const fn kind_format() -> Message<'static> {
    Message::plain("typed.kind.format", "the format is not one that is known")
}

/// A schema says what the values of a type of the application are. An object is a value with named parts.
pub(crate) const fn kind_shape() -> Message<'static> {
    Message::plain("typed.kind.shape", "the type is not an object")
}

/// A schema says what the values of a type of the application are.
pub(crate) const fn kind_schema() -> Message<'static> {
    Message::plain("typed.kind.schema", "the schema is not one that is read")
}

/// A schema says what the values of a type of the application are. The fault is one of the messages under `kind`.
pub(crate) fn of_type<'m>(fault: &'m dyn Says, type_: &'m str) -> Message<'m> {
    let english = format!("{fault}: `{type_}`");
    Message::new("typed.of_type", english)
        .public("fault", fault.said())
        .public("type", type_)
}

/// A schema says what the values of a type of the application are. A format is a word it says of a value, such as `email`. The fault is one of the messages under `kind`. The format is one of the messages under `format`.
pub(crate) fn of_format<'m>(fault: &'m dyn Says, format: &'m dyn Says) -> Message<'m> {
    let english = format!("{fault}: {format}");
    Message::new("typed.of_format", english)
        .public("fault", fault.said())
        .public("format", format.said())
}

/// A schema says what the values of a type of the application are. A format is a word it says of a value, such as `email`. The pointer is a place in the schema.
pub(crate) fn format_meant<'m>(name: &'m str, pointer: &'m str, type_: &'m str, meant: &'m str) -> Message<'m> {
    let english = format!("`{name}` at `{pointer}` of `{type_}`; did you mean `{meant}`?");
    Message::new("typed.format.meant", english)
        .public("name", name)
        .public("pointer", pointer)
        .public("type", type_)
        .public("meant", meant)
}

/// A schema says what the values of a type of the application are. A format is a word it says of a value, such as `email`. The pointer is a place in the schema. What is in backquotes are names in the application's code.
pub(crate) fn format_listed<'m>(name: &'m str, pointer: &'m str, type_: &'m str) -> Message<'m> {
    let english = format!("`{name}` at `{pointer}` of `{type_}`; a string's formats are `lunarlight_schema::FORMATS`, a whole number's `lunarlight_codegen::WIDTHS`, and a number's `float` and `double`");
    Message::new("typed.format.listed", english)
        .public("name", name)
        .public("pointer", pointer)
        .public("type", type_)
}

/// A schema says what the values of a type of the application are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("typed.explained.what", "A type's schema cannot be listed.")
}

/// A schema says what the values of a type of the application are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("typed.explained.means", "Whatever takes the type is not told what its values are.")
}

/// A schema says what the values of a type of the application are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_conflict() -> Sentence<'static> {
    Sentence::plain("typed.explained.todo.conflict", "Give each of the two types a name of its own.")
}

/// A schema says what the values of a type of the application are. A format is a word it says of a value, such as `email`.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_format() -> Sentence<'static> {
    Sentence::plain("typed.explained.todo.format", "Name a format that is known for the value's type.")
}

/// A schema says what the values of a type of the application are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_shape() -> Sentence<'static> {
    Sentence::plain("typed.explained.todo.shape", "Write the type's schema as one of the type `object`.")
}

/// A schema says what the values of a type of the application are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_schema() -> Sentence<'static> {
    Sentence::plain("typed.explained.todo.schema", "Mend the schema of the type, or of one it names.")
}
