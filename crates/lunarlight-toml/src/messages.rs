//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// TOML is a way to write settings as text, a setting on each line.
pub(crate) fn kind_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the file is longer than {limit} byte")
    } else {
        format!("the file is longer than {limit} bytes")
    };
    Message::new("toml.kind.too_large", english)
        .public("limit", limit)
}

/// TOML is a way to write settings as text, a setting on each line.
pub(crate) fn kind_too_many_lines(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the file has more than {limit} line")
    } else {
        format!("the file has more than {limit} lines")
    };
    Message::new("toml.kind.too_many_lines", english)
        .public("limit", limit)
}

/// A list holds values in order, and a table is a group of settings under one name.
pub(crate) fn kind_too_deep(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("lists and tables are nested deeper than {limit}");
    Message::new("toml.kind.too_deep", english)
        .public("limit", limit)
}

/// The path names a setting in the file by the keys that lead to it.
pub(crate) const fn kind_no_path() -> Message<'static> {
    Message::plain("toml.kind.no_path", "the path names no value")
}

/// The path names a setting in the file by the keys that lead to it.
pub(crate) const fn kind_mismatch() -> Message<'static> {
    Message::plain("toml.kind.mismatch", "the path steps into a value of another kind")
}

/// A table is a group of settings under one name. A key is the name of a setting.
pub(crate) const fn kind_key_exists() -> Message<'static> {
    Message::plain("toml.kind.key_exists", "the table has that key already")
}

/// A section of another file is taken into this one. The path names a setting in that file by the keys that lead to it.
pub(crate) const fn kind_no_source() -> Message<'static> {
    Message::plain("toml.kind.no_source", "the path in the file to take from names no value")
}

/// A section of another file is taken into this one. The path names a setting in that file by the keys that lead to it.
pub(crate) const fn kind_source_mismatch() -> Message<'static> {
    Message::plain("toml.kind.source_mismatch", "the path in the file to take from steps into a value of another kind")
}

/// TOML is a way to write settings as text, a setting on each line.
pub(crate) const fn reason_toml() -> Message<'static> {
    Message::plain("toml.reason.toml", "the TOML reader refuses the file")
}

/// TOML is a way to write settings as text, a setting on each line.
pub(crate) const fn reason_refused_setting() -> Message<'static> {
    Message::plain("toml.reason.refused_setting", "the program refuses the setting")
}

/// A key is the name of a setting.
pub(crate) const fn reason_duplicate_key() -> Message<'static> {
    Message::plain("toml.reason.duplicate_key", "a key is written twice")
}

/// TOML is a way to write settings as text, a setting on each line.
pub(crate) const fn reason_unknown_field() -> Message<'static> {
    Message::plain("toml.reason.unknown_field", "a setting is not one that is read")
}

/// TOML is a way to write settings as text, a setting on each line.
pub(crate) const fn reason_missing_field() -> Message<'static> {
    Message::plain("toml.reason.missing_field", "a setting that is needed is missing")
}

/// TOML is a way to write settings as text, a setting on each line.
pub(crate) const fn reason_duplicate_field() -> Message<'static> {
    Message::plain("toml.reason.duplicate_field", "a setting is given twice")
}

/// A type is such as text, a number or a list.
pub(crate) const fn reason_invalid_type() -> Message<'static> {
    Message::plain("toml.reason.invalid_type", "a value is not of the type its setting takes")
}

/// TOML is a way to write settings as text, a setting on each line.
pub(crate) const fn reason_invalid_value() -> Message<'static> {
    Message::plain("toml.reason.invalid_value", "a value is not one its setting takes")
}

/// It is said of a list.
pub(crate) const fn reason_invalid_length() -> Message<'static> {
    Message::plain("toml.reason.invalid_length", "a value holds more or fewer items than its setting takes")
}

/// It is said of a setting that takes one of a few names.
pub(crate) const fn reason_unknown_variant() -> Message<'static> {
    Message::plain("toml.reason.unknown_variant", "a value is not one of the names its setting takes")
}

/// The column is the place of the character on its line, counted from 1.
pub(crate) fn placed(line: impl Into<Whole>, column: impl Into<Whole>, fault: &dyn Says) -> Message<'_> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("line {line}, column {column}: {fault}");
    Message::new("toml.placed", english)
        .public("line", line)
        .public("column", column)
        .public("fault", fault.said())
}

/// The setting is named by the keys that lead to it, such as server.port.
pub(crate) fn placed_setting<'m>(line: impl Into<Whole>, column: impl Into<Whole>, setting: &'m str, fault: &'m dyn Says) -> Message<'m> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("line {line}, column {column}, setting {setting}: {fault}");
    Message::new("toml.placed_setting", english)
        .public("line", line)
        .public("column", column)
        .private("setting", setting)
        .public("fault", fault.said())
}

/// The setting is named by the keys that lead to it, such as server.port.
pub(crate) fn setting<'m>(setting: &'m str, fault: &'m dyn Says) -> Message<'m> {
    let english = format!("setting {setting}: {fault}");
    Message::new("toml.setting", english)
        .private("setting", setting)
        .public("fault", fault.said())
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_larger() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.larger", "The file is larger than this application takes.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_no_path() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.no_path", "The path names no setting the file has.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_mismatch() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.mismatch", "The path goes through a setting of another kind than it names.")
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_key_exists() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.key_exists", "The file has that setting already.")
}

/// A section of another file is taken into this one. The path names a setting in that file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_no_source() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.no_source", "The path names no setting the file to take from has.")
}

/// A section of another file is taken into this one. The path names a setting in that file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_source_mismatch() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.source_mismatch", "The path goes through a setting of the file to take from of another kind than it names, or names no section of it.")
}

/// A key is the name of a setting. A table is a group of settings under one name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_duplicate_key() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.duplicate_key", "A key is written twice in one table.")
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_unknown_field() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.unknown_field", "The file names a setting this application does not read.")
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_missing_field() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.missing_field", "A setting this application needs is missing.")
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_duplicate_field() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.duplicate_field", "A setting is given twice.")
}

/// A type is such as text, a number or a list.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_invalid_type() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.invalid_type", "A setting's value is not of the type this application reads.")
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_invalid_value() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.invalid_value", "A setting's value is not one this application takes.")
}

/// It is said of a list.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_invalid_length() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.invalid_length", "A setting holds more or fewer items than this application takes.")
}

/// It is said of a setting that takes one of a few names.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_unknown_variant() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.unknown_variant", "A setting's value is not one of the names this application takes.")
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_refused() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.refused", "The file is not TOML as this application reads it.")
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_refused_setting() -> Sentence<'static> {
    Sentence::plain("toml.explained.what.refused_setting", "This application refuses a setting in the file by a check of its own.")
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_refused_setting() -> Sentence<'static> {
    Sentence::plain("toml.explained.means.refused_setting", "The application takes none of the file's settings while one is refused.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_no_path() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.no_path", "Check the path against the file, or add the setting where it is missing.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_mismatch() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.mismatch", "Check each step of the path against what the file holds there.")
}

/// TOML is a way to write settings as text, a setting on each line.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_key_exists() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.key_exists", "Set the setting that is there, or add one of another name.")
}

/// A section of another file is taken into this one. The path names a setting in that file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_no_source() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.no_source", "Check the path against the file to take from.")
}

/// A section of another file is taken into this one. The path names a setting in that file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_source_mismatch() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.source_mismatch", "Name a section of the file to take from: a table a header opens, or an item of an array of tables.")
}

/// It is shown beside what is wrong with the file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_refused() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.refused", "Correct the file at that place, as TOML writes it.")
}

/// It is shown beside what is wrong with the file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_refused_setting() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.refused_setting", "Change the setting at that place to one this application takes.")
}

/// It is shown beside what is wrong with the file. A table is a group of settings under one name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_duplicate_key() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.duplicate_key", "Keep one of the two, or move one into the table it belongs in.")
}

/// It is shown beside what is wrong with the file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unknown_field() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.unknown_field", "Take the setting out, or correct its name.")
}

/// It is shown beside what is wrong with the file. A table is a group of settings under one name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_missing_field() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.missing_field", "Add the setting to the table it belongs in.")
}

/// It is shown beside what is wrong with the file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_duplicate_field() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.duplicate_field", "Keep one of the two.")
}

/// It is shown beside what is wrong with the file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_invalid_type() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.invalid_type", "Write the value as the type the setting takes, such as text in quotes.")
}

/// It is shown beside what is wrong with the file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_invalid_value() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.invalid_value", "Write a value the setting takes.")
}

/// It is shown beside what is wrong with the file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_invalid_length() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.invalid_length", "Give the setting as many items as it takes.")
}

/// It is shown beside what is wrong with the file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unknown_variant() -> Sentence<'static> {
    Sentence::plain("toml.explained.todo.unknown_variant", "Write one of the names the setting takes.")
}
