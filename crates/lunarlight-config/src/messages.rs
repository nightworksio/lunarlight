//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The file holds settings, as an application or a person writes them.
pub(crate) fn kind_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the file is longer than {limit} byte")
    } else {
        format!("the file is longer than {limit} bytes")
    };
    Message::new("config.kind.too_large", english)
        .public("limit", limit)
}

/// The file holds settings, as an application or a person writes them.
pub(crate) fn kind_too_many_lines(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the file has more than {limit} line")
    } else {
        format!("the file has more than {limit} lines")
    };
    Message::new("config.kind.too_many_lines", english)
        .public("limit", limit)
}

/// The file holds settings, as an application or a person writes them.
pub(crate) const fn kind_line_break() -> Message<'static> {
    Message::plain("config.kind.line_break", "what is written into one line holds a line end")
}

/// A key is the name of a setting. A section is a group of them.
pub(crate) const fn kind_key() -> Message<'static> {
    Message::plain("config.kind.key", "the format cannot write the key or the section")
}

/// The path names a setting in the file by the keys that lead to it.
pub(crate) const fn kind_path() -> Message<'static> {
    Message::plain("config.kind.path", "the format cannot name the path")
}

/// The path names a setting in the file by the keys that lead to it.
pub(crate) const fn kind_no_path() -> Message<'static> {
    Message::plain("config.kind.no_path", "the path names no value")
}

/// The path names a setting in the file by the keys that lead to it.
pub(crate) const fn kind_mismatch() -> Message<'static> {
    Message::plain("config.kind.mismatch", "the path steps into a value of another kind")
}

/// The path names a setting in the file by the keys that lead to it.
pub(crate) const fn kind_not_scalar() -> Message<'static> {
    Message::plain("config.kind.not_scalar", "the path names what is no single value")
}

/// A key is the name of a setting. A table is a group of settings.
pub(crate) const fn kind_key_exists() -> Message<'static> {
    Message::plain("config.kind.key_exists", "the table has that key already")
}

/// A region is a part of a file the application keeps, between two lines called its marks.
pub(crate) const fn kind_marks() -> Message<'static> {
    Message::plain("config.kind.marks", "the marks could be read as each other or as nothing")
}

/// A region is a part of a file the application keeps, between two lines called its marks.
pub(crate) const fn kind_body() -> Message<'static> {
    Message::plain("config.kind.body", "the region's body holds a line that starts as a mark")
}

/// The file holds settings, as an application or a person writes them.
pub(crate) const fn kind_unclosed() -> Message<'static> {
    Message::plain("config.kind.unclosed", "a quote nothing closes would take the value written")
}

/// INI is a way to write settings as text.
pub(crate) const fn kind_nested() -> Message<'static> {
    Message::plain("config.kind.nested", "a list within a list has no place in an INI file")
}

/// PHP is a language, and the file one of its programs that returns settings.
pub(crate) const fn php_refused() -> Message<'static> {
    Message::plain("config.php.refused", "the file is not PHP as it is read here")
}

/// PHP is a language, and the file one of its programs that returns settings.
pub(crate) const fn php_too_deep() -> Message<'static> {
    Message::plain("config.php.too_deep", "arrays are nested too deep")
}

/// PHP is a language, and the file one of its programs that returns settings.
pub(crate) const fn php_no_array() -> Message<'static> {
    Message::plain("config.php.no_array", "the file returns no array written in it")
}

/// PHP is a language, and the file one of its programs that returns settings. An expression is code that works out a value.
pub(crate) const fn php_expression() -> Message<'static> {
    Message::plain("config.php.expression", "an expression is kept, and never written")
}

/// XML is a way to write settings as text, in elements within each other. A document type says what the elements of a file may be.
pub(crate) const fn xml_doctype() -> Message<'static> {
    Message::plain("config.xml.doctype", "a document type is not read")
}

/// XML is a way to write settings as text, in elements within each other. An entity is a name for a character, such as `&amp;`.
pub(crate) const fn xml_entity() -> Message<'static> {
    Message::plain("config.xml.entity", "an entity is not one of the five XML defines")
}

/// XML is a way to write settings as text, in elements within each other.
pub(crate) const fn xml_too_deep() -> Message<'static> {
    Message::plain("config.xml.too_deep", "elements are nested too deep")
}

/// XML is a way to write settings as text, in elements within each other.
pub(crate) const fn xml_no_root() -> Message<'static> {
    Message::plain("config.xml.no_root", "the file has no element")
}

/// XML is a way to write settings as text, in elements within each other.
pub(crate) const fn xml_malformed() -> Message<'static> {
    Message::plain("config.xml.malformed", "the file is not XML")
}

/// XML is a way to write settings as text, in elements within each other.
pub(crate) const fn xml_unwritable() -> Message<'static> {
    Message::plain("config.xml.unwritable", "the value holds a character XML cannot hold")
}

/// The column is the place of the character on its line, counted from 1.
pub(crate) fn placed(line: impl Into<Whole>, column: impl Into<Whole>, fault: &dyn Says) -> Message<'_> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("line {line}, column {column}: {fault}");
    Message::new("config.placed", english)
        .public("line", line)
        .public("column", column)
        .public("fault", fault.said())
}

/// The setting is named by the keys that lead to it, such as server.port.
pub(crate) fn placed_setting<'m>(line: impl Into<Whole>, column: impl Into<Whole>, setting: &'m str, fault: &'m dyn Says) -> Message<'m> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("line {line}, column {column}, setting {setting}: {fault}");
    Message::new("config.placed_setting", english)
        .public("line", line)
        .public("column", column)
        .private("setting", setting)
        .public("fault", fault.said())
}

/// The setting is named by the keys that lead to it, such as server.port.
pub(crate) fn setting<'m>(setting: &'m str, fault: &'m dyn Says) -> Message<'m> {
    let english = format!("setting {setting}: {fault}");
    Message::new("config.setting", english)
        .private("setting", setting)
        .public("fault", fault.said())
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_larger() -> Sentence<'static> {
    Sentence::plain("config.explained.larger", "The file is larger than this application takes.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_line_break_what() -> Sentence<'static> {
    Sentence::plain("config.explained.line_break.what", "A value holds a line end, which the file holds no value across.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_line_break_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.line_break.todo", "Write the value on one line.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_what() -> Sentence<'static> {
    Sentence::plain("config.explained.key.what", "The setting's name cannot be written in this file.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.key.todo", "Name the setting as the file's own settings are named.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_path_what() -> Sentence<'static> {
    Sentence::plain("config.explained.path.what", "The path names no place this kind of file has.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_path_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.path.todo", "Check the path against the kind of file it is asked of.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_path_what() -> Sentence<'static> {
    Sentence::plain("config.explained.no_path.what", "The path names no setting the file has.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_path_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.no_path.todo", "Check the path against the file, or add the setting where it is missing.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_mismatch_what() -> Sentence<'static> {
    Sentence::plain("config.explained.mismatch.what", "The path goes through a setting of another kind than it names.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_mismatch_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.mismatch.todo", "Check each step of the path against what the file holds there.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_scalar_what() -> Sentence<'static> {
    Sentence::plain("config.explained.not_scalar.what", "The path names a part of the file that holds more than one value.")
}

/// The path names a setting in the file by the keys that lead to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_scalar_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.not_scalar.todo", "Name one of the values it holds, or take the part out by hand.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_exists_what() -> Sentence<'static> {
    Sentence::plain("config.explained.key_exists.what", "The file has that setting already.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_exists_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.key_exists.todo", "Set the setting that is there, or add one of another name.")
}

/// A region is a part of a file the application keeps, between two lines called its marks.
#[cfg(feature = "problem")]
pub(crate) const fn explained_marks_what() -> Sentence<'static> {
    Sentence::plain("config.explained.marks.what", "The marks of the region or the file could be taken for each other.")
}

/// A region is a part of a file the application keeps, between two lines called its marks.
#[cfg(feature = "problem")]
pub(crate) const fn explained_marks_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.marks.todo", "Give each mark text of its own, on one line.")
}

/// A region is a part of a file the application keeps, between two lines called its marks.
#[cfg(feature = "problem")]
pub(crate) const fn explained_body_what() -> Sentence<'static> {
    Sentence::plain("config.explained.body.what", "What would go into the region holds a line that starts as one of its marks.")
}

/// A region is a part of a file the application keeps, between two lines called its marks.
#[cfg(feature = "problem")]
pub(crate) const fn explained_body_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.body.todo", "Take that line out of what is written into the region.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_nested_what() -> Sentence<'static> {
    Sentence::plain("config.explained.nested.what", "A list within a list has no place in the file.")
}

/// The file holds settings, as an application or a person writes them. A key is the name of a setting.
#[cfg(feature = "problem")]
pub(crate) const fn explained_nested_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.nested.todo", "Write the list's items as a list of text, or each under a key of its own.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unclosed_what() -> Sentence<'static> {
    Sentence::plain("config.explained.unclosed.what", "A setting in the file opens a quote that nothing closes.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unclosed_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.unclosed.todo", "Close the quote, or take the setting out, and set the value again.")
}

/// PHP is a language, and the file one of its programs that returns settings.
#[cfg(feature = "problem")]
pub(crate) const fn explained_php_expression_what() -> Sentence<'static> {
    Sentence::plain("config.explained.php.expression.what", "The value holds code, which is never written into the file.")
}

/// PHP is a language, and the file one of its programs that returns settings.
#[cfg(feature = "problem")]
pub(crate) const fn explained_php_expression_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.php.expression.todo", "Write the code into the file by hand, or set a text or an array.")
}

/// PHP is a language, and the file one of its programs that returns settings.
#[cfg(feature = "problem")]
pub(crate) const fn explained_php_no_array_what() -> Sentence<'static> {
    Sentence::plain("config.explained.php.no_array.what", "The file returns no array that is written in it.")
}

/// PHP is a language, and the file one of its programs that returns settings.
#[cfg(feature = "problem")]
pub(crate) const fn explained_php_no_array_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.php.no_array.todo", "Write the settings as an array the file returns.")
}

/// PHP is a language, and the file one of its programs that returns settings.
#[cfg(feature = "problem")]
pub(crate) const fn explained_php_too_deep_what() -> Sentence<'static> {
    Sentence::plain("config.explained.php.too_deep.what", "The file's arrays are nested deeper than this application reads.")
}

/// PHP is a language, and the file one of its programs that returns settings.
#[cfg(feature = "problem")]
pub(crate) const fn explained_php_too_deep_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.php.too_deep.todo", "Move the deepest settings into an array of their own.")
}

/// PHP is a language, and the file one of its programs that returns settings.
#[cfg(feature = "problem")]
pub(crate) const fn explained_php_refused_what() -> Sentence<'static> {
    Sentence::plain("config.explained.php.refused.what", "The file is not PHP as this application reads it.")
}

/// PHP is a language, and the file one of its programs that returns settings.
#[cfg(feature = "problem")]
pub(crate) const fn explained_php_refused_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.php.refused.todo", "Correct the file at that place, as PHP writes it.")
}

/// XML is a way to write settings as text, in elements within each other. A document type says what the elements of a file may be.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_doctype_what() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.doctype.what", "The file has a document type, which this application never reads.")
}

/// XML is a way to write settings as text, in elements within each other. An entity is a name for a text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_doctype_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.doctype.todo", "Take the document type out, and write out what its entities stand for.")
}

/// XML is a way to write settings as text, in elements within each other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_entity_what() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.entity.what", "The file names a character by a name XML does not define.")
}

/// XML is a way to write settings as text, in elements within each other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_entity_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.entity.todo", "Write the character itself, or as a number such as &#160;.")
}

/// XML is a way to write settings as text, in elements within each other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_too_deep_what() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.too_deep.what", "The file's elements are nested deeper than this application reads.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_too_deep_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.too_deep.todo", "Move the deepest settings nearer to the top of the file.")
}

/// XML is a way to write settings as text, in elements within each other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_malformed_what() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.malformed.what", "The file is not XML.")
}

/// XML is a way to write settings as text, in elements within each other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_malformed_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.malformed.todo", "Correct the file at that place, as XML is written.")
}

/// XML is a way to write settings as text, in elements within each other. A control character is one that is not shown.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_unwritable_what() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.unwritable.what", "The value holds a control character, which XML has no way to write.")
}

/// The file holds settings, as an application or a person writes them.
#[cfg(feature = "problem")]
pub(crate) const fn explained_xml_unwritable_todo() -> Sentence<'static> {
    Sentence::plain("config.explained.xml.unwritable.todo", "Take the character out of the value.")
}
