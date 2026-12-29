//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// An argument is a value a program puts in the message.
pub(crate) const fn expected_argument_name() -> Message<'static> {
    Message::plain("messageformat.expected.argument_name", "the name of an argument")
}

/// The comma and the brace are characters to write.
pub(crate) const fn expected_comma_or_close() -> Message<'static> {
    Message::plain("messageformat.expected.comma_or_close", ", or }")
}

/// The type is what an argument is written as, such as `number` or `date`.
pub(crate) const fn expected_type() -> Message<'static> {
    Message::plain("messageformat.expected.type", "a type")
}

/// The comma is a character to write. The cases are the texts one is chosen from.
pub(crate) const fn expected_comma_and_cases() -> Message<'static> {
    Message::plain("messageformat.expected.comma_and_cases", ", and the cases")
}

/// `plural`, `select` and `choice` are words of the syntax, and stay as they are.
pub(crate) const fn expected_plural_or_select() -> Message<'static> {
    Message::plain("messageformat.expected.plural_or_select", "plural or select, which replaced choice,")
}

/// The number is what a count is lessened by before a text is chosen by it.
pub(crate) const fn expected_number_under_hundred() -> Message<'static> {
    Message::plain("messageformat.expected.number_under_hundred", "a number under 100")
}

/// The number is one a text is chosen by, such as the 1 of `=1`.
pub(crate) const fn expected_number() -> Message<'static> {
    Message::plain("messageformat.expected.number", "a number")
}

/// A case is a text one is chosen from, by its name. The brace is a character to write.
pub(crate) const fn expected_case_or_close() -> Message<'static> {
    Message::plain("messageformat.expected.case_or_close", "a case, or }")
}

/// The braces are characters to write around it.
pub(crate) const fn expected_nested() -> Message<'static> {
    Message::plain("messageformat.expected.nested", "a message in { and }")
}

/// The brace is a character to write.
pub(crate) const fn expected_close() -> Message<'static> {
    Message::plain("messageformat.expected.close", "}")
}

/// It is said where something follows a message that is whole.
pub(crate) const fn expected_end() -> Message<'static> {
    Message::plain("messageformat.expected.end", "the end of the message")
}

/// A declaration names a value before the text, and a pattern is the text. The braces are characters to write.
pub(crate) const fn expected_declaration_or_pattern() -> Message<'static> {
    Message::plain("messageformat.expected.declaration_or_pattern", "a declaration, or a pattern in {{ and }}")
}

/// A variable is a value by its name, such as `$count`.
pub(crate) const fn expected_variable() -> Message<'static> {
    Message::plain("messageformat.expected.variable", "a variable")
}

/// It is a space, a tab or a line break.
pub(crate) const fn expected_space() -> Message<'static> {
    Message::plain("messageformat.expected.space", "white space")
}

/// The sign is a character to write.
pub(crate) const fn expected_equals() -> Message<'static> {
    Message::plain("messageformat.expected.equals", "=")
}

/// An expression is the part of a message a value is put in place of. The braces are characters to write.
pub(crate) const fn expected_expression() -> Message<'static> {
    Message::plain("messageformat.expected.expression", "an expression in { and }")
}

/// A variable is a value by its name, such as `$count`.
pub(crate) const fn expected_space_and_variable() -> Message<'static> {
    Message::plain("messageformat.expected.space_and_variable", "white space and a variable")
}

/// A variant is a text one is chosen from.
pub(crate) const fn expected_space_and_variant() -> Message<'static> {
    Message::plain("messageformat.expected.space_and_variant", "white space and a variant")
}

/// A pattern is the text of a variant. The braces are characters to write.
pub(crate) const fn expected_space_or_pattern() -> Message<'static> {
    Message::plain("messageformat.expected.space_or_pattern", "white space, or a pattern in {{ and }}")
}

/// The backslash is a character to write before one that has a meaning of its own.
pub(crate) const fn expected_escape() -> Message<'static> {
    Message::plain("messageformat.expected.escape", "a \\ before this character, or another character")
}

/// The braces are characters to write.
pub(crate) const fn expected_close_pattern() -> Message<'static> {
    Message::plain("messageformat.expected.close_pattern", "}}")
}

/// A function is what writes a value, by its name, such as `:number`.
pub(crate) const fn expected_function() -> Message<'static> {
    Message::plain("messageformat.expected.function", "a function")
}

/// The name is that of a variable, a function or an option.
pub(crate) const fn expected_name() -> Message<'static> {
    Message::plain("messageformat.expected.name", "a name")
}

/// The value is that of an option, or one a text is chosen by.
pub(crate) const fn expected_value() -> Message<'static> {
    Message::plain("messageformat.expected.value", "a value")
}

/// The | is a character to write.
pub(crate) const fn expected_close_quote() -> Message<'static> {
    Message::plain("messageformat.expected.close_quote", "the | after a value")
}

/// It is said of a message, or of a message with its values.
pub(crate) const fn kind_too_long() -> Message<'static> {
    Message::plain("messageformat.kind.too_long", "the message is too long")
}

/// It is said of a message whose cases hold messages of their own.
pub(crate) fn kind_too_deep(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("there are over {most} messages within each other");
    Message::new("messageformat.kind.too_deep", english)
        .public("most", most)
}

/// The part is one of the messages under `expected`, such as `a name`.
pub(crate) fn kind_syntax_error(part: &dyn Says) -> Message<'_> {
    let english = format!("{part} should be here");
    Message::new("messageformat.kind.syntax_error", english)
        .public("part", part.said())
}

/// A variant is a text one is chosen from, by its keys, and a selector a value it is chosen by.
pub(crate) const fn kind_variant_key_mismatch() -> Message<'static> {
    Message::plain("messageformat.kind.variant_key_mismatch", "the variant does not have one key for each selector")
}

/// A variant is a text one is chosen from, by the values it is for.
pub(crate) const fn kind_missing_fallback_variant() -> Message<'static> {
    Message::plain("messageformat.kind.missing_fallback_variant", "no variant is there for every other value")
}

/// A variable is a value by its name, and a text is chosen by it.
pub(crate) const fn kind_missing_selector_annotation() -> Message<'static> {
    Message::plain("messageformat.kind.missing_selector_annotation", "nothing says how to choose by this variable")
}

/// A variable is a value by its name.
pub(crate) const fn kind_duplicate_declaration() -> Message<'static> {
    Message::plain("messageformat.kind.duplicate_declaration", "the variable was declared or used before")
}

/// An option says how a value is written, by its name.
pub(crate) const fn kind_duplicate_option_name() -> Message<'static> {
    Message::plain("messageformat.kind.duplicate_option_name", "the option is there twice")
}

/// A variant is a text one is chosen from, by its keys.
pub(crate) const fn kind_duplicate_variant() -> Message<'static> {
    Message::plain("messageformat.kind.duplicate_variant", "another variant has the same keys")
}

/// A variable is a value by its name.
pub(crate) const fn kind_unresolved_variable() -> Message<'static> {
    Message::plain("messageformat.kind.unresolved_variable", "there is no value for the variable")
}

/// A function is what writes a value, by its name.
pub(crate) const fn kind_unknown_function() -> Message<'static> {
    Message::plain("messageformat.kind.unknown_function", "there is no such function")
}

/// A text is chosen by the value.
pub(crate) const fn kind_bad_selector() -> Message<'static> {
    Message::plain("messageformat.kind.bad_selector", "nothing can be chosen by this value")
}

/// A function is what writes a value, by its name.
pub(crate) const fn kind_bad_operand() -> Message<'static> {
    Message::plain("messageformat.kind.bad_operand", "the function cannot take this value")
}

/// A function is what writes a value, and its options say how.
pub(crate) const fn kind_bad_option() -> Message<'static> {
    Message::plain("messageformat.kind.bad_option", "the function cannot take these options")
}

/// The key is what a text is chosen by, and the selector the value it is compared with.
pub(crate) const fn kind_bad_variant_key() -> Message<'static> {
    Message::plain("messageformat.kind.bad_variant_key", "the key is none the selector chooses by")
}

/// A function is what writes a value, and its options say how.
pub(crate) const fn kind_unsupported_operation() -> Message<'static> {
    Message::plain("messageformat.kind.unsupported_operation", "the function cannot do what its options ask")
}

/// The functions are those of the application that writes the message.
pub(crate) fn kind_too_many_calls(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the message calls the application's functions over {most} times");
    Message::new("messageformat.kind.too_many_calls", english)
        .public("most", most)
}

/// What is one of the messages under `kind`, `placeholder` or `plural_forms`. The byte is where in the text it is, counted from 0.
pub(crate) fn at(what: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{what} (at byte {at})");
    Message::new("messageformat.at", english)
        .public("what", what.said())
        .public("at", at)
}

/// It is a part of a sentence, which `plural_forms.syntax_error` ends. A field is a name with a value.
pub(crate) const fn plural_forms_expected_field_name() -> Message<'static> {
    Message::plain("messageformat.plural_forms.expected.field_name", "a field name")
}

/// It is a part of a sentence, which `plural_forms.syntax_error` ends. The sign is a character to write.
pub(crate) const fn plural_forms_expected_equals() -> Message<'static> {
    Message::plain("messageformat.plural_forms.expected.equals", "`=`")
}

/// It is a part of a sentence, which `plural_forms.syntax_error` ends.
pub(crate) const fn plural_forms_expected_number() -> Message<'static> {
    Message::plain("messageformat.plural_forms.expected.number", "a number")
}

/// It is a part of a sentence, which `plural_forms.syntax_error` ends. The sign is a character to write.
pub(crate) const fn plural_forms_expected_semicolon() -> Message<'static> {
    Message::plain("messageformat.plural_forms.expected.semicolon", "`;`")
}

/// It is a part of a sentence, which `plural_forms.syntax_error` ends. An operator is a sign such as + or `==`.
pub(crate) const fn plural_forms_expected_operator() -> Message<'static> {
    Message::plain("messageformat.plural_forms.expected.operator", "an operator")
}

/// It is a part of a sentence, which `plural_forms.syntax_error` ends. The sign is a character to write.
pub(crate) const fn plural_forms_expected_colon() -> Message<'static> {
    Message::plain("messageformat.plural_forms.expected.colon", "`:`")
}

/// It is a part of a sentence, which `plural_forms.syntax_error` ends. The sign is a character to write.
pub(crate) const fn plural_forms_expected_close() -> Message<'static> {
    Message::plain("messageformat.plural_forms.expected.close", "`)`")
}

/// It is a part of a sentence, which `plural_forms.syntax_error` ends. An operand is what stands beside an operator: a number, the count or an expression.
pub(crate) const fn plural_forms_expected_operand() -> Message<'static> {
    Message::plain("messageformat.plural_forms.expected.operand", "an operand")
}

/// The plural forms are the header's value.
pub(crate) fn plural_forms_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the plural forms are longer than {most} bytes");
    Message::new("messageformat.plural_forms.too_long", english)
        .public("most", most)
}

/// A node is a number, the count or an operator of the expression.
pub(crate) fn plural_forms_too_many(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the expression has more than {most} nodes");
    Message::new("messageformat.plural_forms.too_many", english)
        .public("most", most)
}

/// The signs are ones of the expression.
pub(crate) fn plural_forms_too_deep(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("more than {most} parentheses, `!` and `?` are open at once");
    Message::new("messageformat.plural_forms.too_deep", english)
        .public("most", most)
}

/// The number is one of the expression.
pub(crate) const fn plural_forms_too_large() -> Message<'static> {
    Message::plain("messageformat.plural_forms.too_large", "the number is too large")
}

/// The part is one of the messages under `plural_forms.expected`, such as `a number`.
pub(crate) fn plural_forms_syntax_error(part: &dyn Says) -> Message<'_> {
    let english = format!("{part} should be here");
    Message::new("messageformat.plural_forms.syntax_error", english)
        .public("part", part.said())
}

/// `nplurals` is the field that says how many forms there are.
pub(crate) fn plural_forms_forms_out_of_range(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("nplurals is not from 1 to {most}");
    Message::new("messageformat.plural_forms.forms_out_of_range", english)
        .public("most", most)
}

/// `nplurals` and `plural` are the names of the two fields.
pub(crate) const fn plural_forms_unknown_field() -> Message<'static> {
    Message::plain("messageformat.plural_forms.unknown_field", "the field is neither nplurals nor plural")
}

/// A field is a name with a value.
pub(crate) const fn plural_forms_duplicate_field() -> Message<'static> {
    Message::plain("messageformat.plural_forms.duplicate_field", "the field is there twice")
}

/// `nplurals` is the field that says how many forms there are.
pub(crate) const fn plural_forms_missing_nplurals() -> Message<'static> {
    Message::plain("messageformat.plural_forms.missing_nplurals", "nplurals is missing")
}

/// `plural` is the field that says which form a count takes.
pub(crate) const fn plural_forms_missing_plural() -> Message<'static> {
    Message::plain("messageformat.plural_forms.missing_plural", "plural is missing")
}

/// The expression says which form of a word a count takes.
pub(crate) const fn evaluation_division_by_zero() -> Message<'static> {
    Message::plain("messageformat.evaluation.division_by_zero", "the expression divides by zero")
}

/// The expression says which form of a word a count takes, and a node is a number, the count or an operator of it.
pub(crate) fn evaluation_too_deep(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the expression is more than {most} nodes deep");
    Message::new("messageformat.evaluation.too_deep", english)
        .public("most", most)
}

/// It is said of a text that was given as a number.
pub(crate) const fn number() -> Message<'static> {
    Message::plain("messageformat.number", "not a number, or one with too many digits")
}

/// The text is what was given as a count, between quotes. A count is of things, such as files.
pub(crate) fn count(text: &str, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = format!("{text} is no count: a count is a whole number from 0 to {most}, in decimal");
    Message::new("messageformat.count", english)
        .private("text", text)
        .public("most", most)
}

/// The message is a text with parts a program puts values in place of.
pub(crate) fn placeholder_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the message is longer than {most} bytes");
    Message::new("messageformat.placeholder.too_long", english)
        .public("most", most)
}

/// A placeholder is a part of a text a program puts a value in place of.
pub(crate) fn placeholder_too_many(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the message has more than {most} placeholders");
    Message::new("messageformat.placeholder.too_many", english)
        .public("most", most)
}

/// A placeholder is a part of a text a program puts a value in place of, and an argument one of the values, by its number.
pub(crate) fn placeholder_too_large(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the placeholder names an argument past {most}");
    Message::new("messageformat.placeholder.too_large", english)
        .public("most", most)
}

/// A placeholder is a part of a text a program puts a value in place of.
pub(crate) const fn placeholder_unterminated() -> Message<'static> {
    Message::plain("messageformat.placeholder.unterminated", "the placeholder is not closed")
}

/// A conversion is the letter a placeholder ends in, such as the d of %d, which says how a value is written.
pub(crate) const fn placeholder_unknown_conversion() -> Message<'static> {
    Message::plain("messageformat.placeholder.unknown_conversion", "the placeholder ends in no conversion its syntax has")
}

/// An argument is a value a program puts in the text.
pub(crate) const fn placeholder_mixed_arguments() -> Message<'static> {
    Message::plain("messageformat.placeholder.mixed_arguments", "the message takes arguments both by their place and in their order or by name")
}

/// An argument is a value a program puts in the text, and its place its number, such as the 1 of `%1$s`.
pub(crate) const fn placeholder_not_positional() -> Message<'static> {
    Message::plain("messageformat.placeholder.not_positional", "the string takes more than one argument, and not each by its place")
}

/// An argument is a value a program puts in the text, by its number.
pub(crate) const fn placeholder_bad_position() -> Message<'static> {
    Message::plain("messageformat.placeholder.bad_position", "the placeholder names argument 0, and the first is 1")
}

/// A placeholder is a part of a text a program puts a value in place of, by its name.
pub(crate) const fn placeholder_empty_name() -> Message<'static> {
    Message::plain("messageformat.placeholder.empty_name", "the placeholder names nothing")
}

/// A placeholder is a part of a text a program puts a value in place of, by its name.
pub(crate) const fn placeholder_bad_name() -> Message<'static> {
    Message::plain("messageformat.placeholder.bad_name", "the placeholder has a character no name may have")
}

/// An escape is a sign with another after it, which together stand for one character.
pub(crate) const fn placeholder_bad_escape() -> Message<'static> {
    Message::plain("messageformat.placeholder.bad_escape", "the escape is not one the syntax has")
}

/// The brace is one that closes a placeholder.
pub(crate) const fn placeholder_unmatched_brace() -> Message<'static> {
    Message::plain("messageformat.placeholder.unmatched_brace", "the brace closes nothing")
}

/// The delimiters are the signs a placeholder of the template starts and ends with.
pub(crate) const fn placeholder_set_delimiters() -> Message<'static> {
    Message::plain("messageformat.placeholder.set_delimiters", "the template changes its delimiters")
}

/// A placeholder is a part of a text a program puts a value in place of.
pub(crate) const fn placeholder_too_deep() -> Message<'static> {
    Message::plain("messageformat.placeholder.too_deep", "the placeholder is within others deeper than the syntax reads")
}

/// The text is made longer, as a translation may be.
pub(crate) fn pseudo_share_out_of_bounds(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the text is lengthened by {most} in 100 at most");
    Message::new("messageformat.pseudo.share_out_of_bounds", english)
        .public("most", most)
}

/// The bracket is a text written before or after each message.
pub(crate) fn pseudo_bracket_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a bracket is {most} bytes at most");
    Message::new("messageformat.pseudo.bracket_too_long", english)
        .public("most", most)
}

/// The bracket is a text written before or after each message. The characters are some that have a meaning in one.
pub(crate) fn pseudo_bracket_character(characters: &str) -> Message<'_> {
    let english = format!("a bracket holds no control character and none of {characters}");
    Message::new("messageformat.pseudo.bracket_character", english)
        .public("characters", characters)
}

/// The message is one written with accents, brackets and more length.
pub(crate) fn pseudo_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the pseudo-localised message is longer than {most} bytes");
    Message::new("messageformat.pseudo.too_long", english)
        .public("most", most)
}

/// The ranges are parts of the text that stay as they are, each from one byte to another.
pub(crate) const fn pseudo_keep_out_of_place() -> Message<'static> {
    Message::plain("messageformat.pseudo.keep_out_of_place", "the ranges to keep are in order, within the text and between its characters")
}

/// It is said where nothing more is known of what is wrong.
pub(crate) const fn unreadable() -> Message<'static> {
    Message::plain("messageformat.unreadable", "the message cannot be read")
}

/// The message is a text in which a program puts values.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_what() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.text.what", "Something is wrong with the message.")
}

/// The text is that of a message with its values in it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_written() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.text.written", "Its text is there, but a part of it may be missing or another than was meant.")
}

/// The value is one a program puts in the message.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_give_value() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.text.give_value", "Give the message a value for it.")
}

/// The values are those a program puts in the message.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_check_values() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.text.check_values", "Check the values the message is given, and what it does with them.")
}

/// It is said of a message that is too long, or has too many parts within each other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_too_much() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.text.too_much", "There is more in it than a message may have.")
}

/// It is said of a message that is too long, or has too many parts within each other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_split() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.text.split", "Make several messages of it.")
}

/// It is said of a message that cannot be read.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_unwritten() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.text.unwritten", "Nothing is written of it.")
}

/// The place is the byte the detail names, a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_text_correct() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.text.correct", "Correct the message there.")
}

/// `Plural-Forms` is the name of the header. A catalog holds the messages of a program in one language.
#[cfg(feature = "problem")]
pub(crate) const fn explained_header_what() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.header.what", "The Plural-Forms header of the catalog cannot be read.")
}

/// gettext is the name of the program that reads the catalog, and a form is one a word takes for a count.
#[cfg(feature = "problem")]
pub(crate) const fn explained_header_means() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.header.means", "gettext would take another form for some counts than the header means.")
}

/// The place is the byte the detail names, a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_header_todo() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.header.todo", "Correct the header there.")
}

/// `Plural-Forms` is the name of the header the expression is in, which says which form of a word a count takes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_evaluation_what() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.evaluation.what", "The Plural-Forms expression has no value for a count.")
}

/// gettext is the name of the program that reads the catalog, and a form is one a word takes for a count.
#[cfg(feature = "problem")]
pub(crate) const fn explained_evaluation_means() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.evaluation.means", "gettext shows the first form for that count.")
}

/// The header is `Plural-Forms`, of a catalog of gettext.
#[cfg(feature = "problem")]
pub(crate) const fn explained_evaluation_todo() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.evaluation.todo", "Correct the expression of the header.")
}

/// The number is one that was given as a text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_number_what() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.number.what", "A number could not be read.")
}

/// The message is a text in which a program puts values.
#[cfg(feature = "problem")]
pub(crate) const fn explained_number_means() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.number.means", "No message is formatted with it.")
}

/// The numbers are examples of how one is written, with a point before the decimals.
#[cfg(feature = "problem")]
pub(crate) const fn explained_number_todo() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.number.todo", "Write it as a message writes a number, such as 12, -0.5 or 6.02e23, with no more digits than a number holds.")
}

/// A count is of things, such as files.
#[cfg(feature = "problem")]
pub(crate) const fn explained_count_what() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.count.what", "A count could not be read.")
}

/// A plural form is the one a word takes for a count.
#[cfg(feature = "problem")]
pub(crate) const fn explained_count_means() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.count.means", "No plural form is chosen by it.")
}

/// A count is of things, such as files.
#[cfg(feature = "problem")]
pub(crate) const fn explained_count_todo() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.count.todo", "Give a whole number of 0 or more in decimal digits, no larger than 64 bits hold.")
}

/// A placeholder is a part of a text a program puts a value in place of.
#[cfg(feature = "problem")]
pub(crate) const fn explained_placeholder_what() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.placeholder.what", "The placeholders of a message cannot be told.")
}

/// The source is the text the translation was made of.
#[cfg(feature = "problem")]
pub(crate) const fn explained_placeholder_means() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.placeholder.means", "Its translation cannot be checked against its source, and the program that writes it may write something else than was meant.")
}

/// A placeholder is a part of a text a program puts a value in place of. The place is the byte the detail names, a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_placeholder_todo() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.placeholder.todo", "Correct the placeholder there.")
}

/// A pseudo-localised message is written with accents, brackets and more length, for whoever tests a program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pseudo_what() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.pseudo.what", "A message could not be written as a pseudo-localised one.")
}

/// The message is one written with accents, brackets and more length.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pseudo_longer() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.pseudo.longer", "What would be written is longer than a message that is read.")
}

/// The share is by how much a message is made longer.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pseudo_shorten() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.pseudo.shorten", "Lengthen it by a smaller share, or make several messages of it.")
}

/// The message is a text in which a program puts values.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pseudo_correct() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.pseudo.correct", "Correct the message.")
}

/// The ranges are parts of the text that stay as they are, each from one byte to another.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pseudo_order() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.pseudo.order", "Give the ranges in order, as bytes of the text, each around whole characters.")
}

/// The options are how much longer a message is made, and the brackets around it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pseudo_options() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.pseudo.options", "No message is written with these options.")
}

/// The share is by how much a message is made longer, and the brackets are around it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pseudo_bounds() -> Sentence<'static> {
    Sentence::plain("messageformat.explained.pseudo.bounds", "Give a share and brackets within their bounds, and brackets without a character a message gives a meaning.")
}
