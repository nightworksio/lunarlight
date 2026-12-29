// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** An argument is a value a program puts in the message. */
export function expectedArgumentName(): said.Message {
    return new said.Message('messageformat.expected.argument_name', 'the name of an argument');
}

/** The comma and the brace are characters to write. */
export function expectedCommaOrClose(): said.Message {
    return new said.Message('messageformat.expected.comma_or_close', ', or }');
}

/** The type is what an argument is written as, such as `number` or `date`. */
export function expectedType(): said.Message {
    return new said.Message('messageformat.expected.type', 'a type');
}

/** The comma is a character to write. The cases are the texts one is chosen from. */
export function expectedCommaAndCases(): said.Message {
    return new said.Message('messageformat.expected.comma_and_cases', ', and the cases');
}

/** `plural`, `select` and `choice` are words of the syntax, and stay as they are. */
export function expectedPluralOrSelect(): said.Message {
    return new said.Message('messageformat.expected.plural_or_select', 'plural or select, which replaced choice,');
}

/** The number is what a count is lessened by before a text is chosen by it. */
export function expectedNumberUnderHundred(): said.Message {
    return new said.Message('messageformat.expected.number_under_hundred', 'a number under 100');
}

/** The number is one a text is chosen by, such as the 1 of `=1`. */
export function expectedNumber(): said.Message {
    return new said.Message('messageformat.expected.number', 'a number');
}

/** A case is a text one is chosen from, by its name. The brace is a character to write. */
export function expectedCaseOrClose(): said.Message {
    return new said.Message('messageformat.expected.case_or_close', 'a case, or }');
}

/** The braces are characters to write around it. */
export function expectedNested(): said.Message {
    return new said.Message('messageformat.expected.nested', 'a message in { and }');
}

/** The brace is a character to write. */
export function expectedClose(): said.Message {
    return new said.Message('messageformat.expected.close', '}');
}

/** It is said where something follows a message that is whole. */
export function expectedEnd(): said.Message {
    return new said.Message('messageformat.expected.end', 'the end of the message');
}

/** A declaration names a value before the text, and a pattern is the text. The braces are characters to write. */
export function expectedDeclarationOrPattern(): said.Message {
    return new said.Message('messageformat.expected.declaration_or_pattern', 'a declaration, or a pattern in {{ and }}');
}

/** A variable is a value by its name, such as `$count`. */
export function expectedVariable(): said.Message {
    return new said.Message('messageformat.expected.variable', 'a variable');
}

/** It is a space, a tab or a line break. */
export function expectedSpace(): said.Message {
    return new said.Message('messageformat.expected.space', 'white space');
}

/** The sign is a character to write. */
export function expectedEquals(): said.Message {
    return new said.Message('messageformat.expected.equals', '=');
}

/** An expression is the part of a message a value is put in place of. The braces are characters to write. */
export function expectedExpression(): said.Message {
    return new said.Message('messageformat.expected.expression', 'an expression in { and }');
}

/** A variable is a value by its name, such as `$count`. */
export function expectedSpaceAndVariable(): said.Message {
    return new said.Message('messageformat.expected.space_and_variable', 'white space and a variable');
}

/** A variant is a text one is chosen from. */
export function expectedSpaceAndVariant(): said.Message {
    return new said.Message('messageformat.expected.space_and_variant', 'white space and a variant');
}

/** A pattern is the text of a variant. The braces are characters to write. */
export function expectedSpaceOrPattern(): said.Message {
    return new said.Message('messageformat.expected.space_or_pattern', 'white space, or a pattern in {{ and }}');
}

/** The backslash is a character to write before one that has a meaning of its own. */
export function expectedEscape(): said.Message {
    return new said.Message('messageformat.expected.escape', String.raw`a \ before this character, or another character`);
}

/** The braces are characters to write. */
export function expectedClosePattern(): said.Message {
    return new said.Message('messageformat.expected.close_pattern', '}}');
}

/** A function is what writes a value, by its name, such as `:number`. */
export function expectedFunction(): said.Message {
    return new said.Message('messageformat.expected.function', 'a function');
}

/** The name is that of a variable, a function or an option. */
export function expectedName(): said.Message {
    return new said.Message('messageformat.expected.name', 'a name');
}

/** The value is that of an option, or one a text is chosen by. */
export function expectedValue(): said.Message {
    return new said.Message('messageformat.expected.value', 'a value');
}

/** The | is a character to write. */
export function expectedCloseQuote(): said.Message {
    return new said.Message('messageformat.expected.close_quote', 'the | after a value');
}

/** It is said of a message, or of a message with its values. */
export function kindTooLong(): said.Message {
    return new said.Message('messageformat.kind.too_long', 'the message is too long');
}

/** It is said of a message whose cases hold messages of their own. */
export function kindTooDeep(most: number | bigint): said.Message {
    return new said.Message('messageformat.kind.too_deep', `there are over ${most} messages within each other`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The part is one of the messages under `expected`, such as `a name`. */
export function kindSyntaxError(part: said.Message): said.Message {
    return new said.Message('messageformat.kind.syntax_error', `${part.english} should be here`, [
        said.publicly('part', said.nested(part.said)),
    ]);
}

/** A variant is a text one is chosen from, by its keys, and a selector a value it is chosen by. */
export function kindVariantKeyMismatch(): said.Message {
    return new said.Message('messageformat.kind.variant_key_mismatch', 'the variant does not have one key for each selector');
}

/** A variant is a text one is chosen from, by the values it is for. */
export function kindMissingFallbackVariant(): said.Message {
    return new said.Message('messageformat.kind.missing_fallback_variant', 'no variant is there for every other value');
}

/** A variable is a value by its name, and a text is chosen by it. */
export function kindMissingSelectorAnnotation(): said.Message {
    return new said.Message('messageformat.kind.missing_selector_annotation', 'nothing says how to choose by this variable');
}

/** A variable is a value by its name. */
export function kindDuplicateDeclaration(): said.Message {
    return new said.Message('messageformat.kind.duplicate_declaration', 'the variable was declared or used before');
}

/** An option says how a value is written, by its name. */
export function kindDuplicateOptionName(): said.Message {
    return new said.Message('messageformat.kind.duplicate_option_name', 'the option is there twice');
}

/** A variant is a text one is chosen from, by its keys. */
export function kindDuplicateVariant(): said.Message {
    return new said.Message('messageformat.kind.duplicate_variant', 'another variant has the same keys');
}

/** A variable is a value by its name. */
export function kindUnresolvedVariable(): said.Message {
    return new said.Message('messageformat.kind.unresolved_variable', 'there is no value for the variable');
}

/** A function is what writes a value, by its name. */
export function kindUnknownFunction(): said.Message {
    return new said.Message('messageformat.kind.unknown_function', 'there is no such function');
}

/** A text is chosen by the value. */
export function kindBadSelector(): said.Message {
    return new said.Message('messageformat.kind.bad_selector', 'nothing can be chosen by this value');
}

/** A function is what writes a value, by its name. */
export function kindBadOperand(): said.Message {
    return new said.Message('messageformat.kind.bad_operand', 'the function cannot take this value');
}

/** A function is what writes a value, and its options say how. */
export function kindBadOption(): said.Message {
    return new said.Message('messageformat.kind.bad_option', 'the function cannot take these options');
}

/** The key is what a text is chosen by, and the selector the value it is compared with. */
export function kindBadVariantKey(): said.Message {
    return new said.Message('messageformat.kind.bad_variant_key', 'the key is none the selector chooses by');
}

/** A function is what writes a value, and its options say how. */
export function kindUnsupportedOperation(): said.Message {
    return new said.Message('messageformat.kind.unsupported_operation', 'the function cannot do what its options ask');
}

/** The functions are those of the application that writes the message. */
export function kindTooManyCalls(most: number | bigint): said.Message {
    return new said.Message('messageformat.kind.too_many_calls', `the message calls the application's functions over ${most} times`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** What is one of the messages under `kind`, `placeholder` or `plural_forms`. The byte is where in the text it is, counted from 0. */
export function at(what: said.Message, at: number | bigint): said.Message {
    return new said.Message('messageformat.at', `${what.english} (at byte ${at})`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('at', said.whole(at)),
    ]);
}

/** It is a part of a sentence, which `plural_forms.syntax_error` ends. A field is a name with a value. */
export function pluralFormsExpectedFieldName(): said.Message {
    return new said.Message('messageformat.plural_forms.expected.field_name', 'a field name');
}

/** It is a part of a sentence, which `plural_forms.syntax_error` ends. The sign is a character to write. */
export function pluralFormsExpectedEquals(): said.Message {
    return new said.Message('messageformat.plural_forms.expected.equals', '`=`');
}

/** It is a part of a sentence, which `plural_forms.syntax_error` ends. */
export function pluralFormsExpectedNumber(): said.Message {
    return new said.Message('messageformat.plural_forms.expected.number', 'a number');
}

/** It is a part of a sentence, which `plural_forms.syntax_error` ends. The sign is a character to write. */
export function pluralFormsExpectedSemicolon(): said.Message {
    return new said.Message('messageformat.plural_forms.expected.semicolon', '`;`');
}

/** It is a part of a sentence, which `plural_forms.syntax_error` ends. An operator is a sign such as + or `==`. */
export function pluralFormsExpectedOperator(): said.Message {
    return new said.Message('messageformat.plural_forms.expected.operator', 'an operator');
}

/** It is a part of a sentence, which `plural_forms.syntax_error` ends. The sign is a character to write. */
export function pluralFormsExpectedColon(): said.Message {
    return new said.Message('messageformat.plural_forms.expected.colon', '`:`');
}

/** It is a part of a sentence, which `plural_forms.syntax_error` ends. The sign is a character to write. */
export function pluralFormsExpectedClose(): said.Message {
    return new said.Message('messageformat.plural_forms.expected.close', '`)`');
}

/** It is a part of a sentence, which `plural_forms.syntax_error` ends. An operand is what stands beside an operator: a number, the count or an expression. */
export function pluralFormsExpectedOperand(): said.Message {
    return new said.Message('messageformat.plural_forms.expected.operand', 'an operand');
}

/** The plural forms are the header's value. */
export function pluralFormsTooLong(most: number | bigint): said.Message {
    return new said.Message('messageformat.plural_forms.too_long', `the plural forms are longer than ${most} bytes`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** A node is a number, the count or an operator of the expression. */
export function pluralFormsTooMany(most: number | bigint): said.Message {
    return new said.Message('messageformat.plural_forms.too_many', `the expression has more than ${most} nodes`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The signs are ones of the expression. */
export function pluralFormsTooDeep(most: number | bigint): said.Message {
    return new said.Message('messageformat.plural_forms.too_deep', `more than ${most} parentheses, \`!\` and \`?\` are open at once`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The number is one of the expression. */
export function pluralFormsTooLarge(): said.Message {
    return new said.Message('messageformat.plural_forms.too_large', 'the number is too large');
}

/** The part is one of the messages under `plural_forms.expected`, such as `a number`. */
export function pluralFormsSyntaxError(part: said.Message): said.Message {
    return new said.Message('messageformat.plural_forms.syntax_error', `${part.english} should be here`, [
        said.publicly('part', said.nested(part.said)),
    ]);
}

/** `nplurals` is the field that says how many forms there are. */
export function pluralFormsFormsOutOfRange(most: number | bigint): said.Message {
    return new said.Message('messageformat.plural_forms.forms_out_of_range', `nplurals is not from 1 to ${most}`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** `nplurals` and `plural` are the names of the two fields. */
export function pluralFormsUnknownField(): said.Message {
    return new said.Message('messageformat.plural_forms.unknown_field', 'the field is neither nplurals nor plural');
}

/** A field is a name with a value. */
export function pluralFormsDuplicateField(): said.Message {
    return new said.Message('messageformat.plural_forms.duplicate_field', 'the field is there twice');
}

/** `nplurals` is the field that says how many forms there are. */
export function pluralFormsMissingNplurals(): said.Message {
    return new said.Message('messageformat.plural_forms.missing_nplurals', 'nplurals is missing');
}

/** `plural` is the field that says which form a count takes. */
export function pluralFormsMissingPlural(): said.Message {
    return new said.Message('messageformat.plural_forms.missing_plural', 'plural is missing');
}

/** The expression says which form of a word a count takes. */
export function evaluationDivisionByZero(): said.Message {
    return new said.Message('messageformat.evaluation.division_by_zero', 'the expression divides by zero');
}

/** The expression says which form of a word a count takes, and a node is a number, the count or an operator of it. */
export function evaluationTooDeep(most: number | bigint): said.Message {
    return new said.Message('messageformat.evaluation.too_deep', `the expression is more than ${most} nodes deep`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The text is made longer, as a translation may be. */
export function pseudoShareOutOfBounds(most: number | bigint): said.Message {
    return new said.Message('messageformat.pseudo.share_out_of_bounds', `the text is lengthened by ${most} in 100 at most`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The bracket is a text written before or after each message. */
export function pseudoBracketTooLong(most: number | bigint): said.Message {
    return new said.Message('messageformat.pseudo.bracket_too_long', `a bracket is ${most} bytes at most`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The bracket is a text written before or after each message. The characters are some that have a meaning in one. */
export function pseudoBracketCharacter(characters: string): said.Message {
    return new said.Message('messageformat.pseudo.bracket_character', `a bracket holds no control character and none of ${characters}`, [
        said.publicly('characters', said.text(characters)),
    ]);
}

/** The message is one written with accents, brackets and more length. */
export function pseudoTooLong(most: number | bigint): said.Message {
    return new said.Message('messageformat.pseudo.too_long', `the pseudo-localised message is longer than ${most} bytes`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The ranges are parts of the text that stay as they are, each from one byte to another. */
export function pseudoKeepOutOfPlace(): said.Message {
    return new said.Message('messageformat.pseudo.keep_out_of_place', 'the ranges to keep are in order, within the text and between its characters');
}

/** The message is a text in which a program puts values. */
export function explainedTextWhat(): said.Sentence {
    return new said.Sentence('messageformat.explained.text.what', 'Something is wrong with the message.');
}

/** The text is that of a message with its values in it. */
export function explainedTextWritten(): said.Sentence {
    return new said.Sentence('messageformat.explained.text.written', 'Its text is there, but a part of it may be missing or another than was meant.');
}

/** The value is one a program puts in the message. */
export function explainedTextGiveValue(): said.Sentence {
    return new said.Sentence('messageformat.explained.text.give_value', 'Give the message a value for it.');
}

/** The values are those a program puts in the message. */
export function explainedTextCheckValues(): said.Sentence {
    return new said.Sentence('messageformat.explained.text.check_values', 'Check the values the message is given, and what it does with them.');
}

/** It is said of a message that is too long, or has too many parts within each other. */
export function explainedTextTooMuch(): said.Sentence {
    return new said.Sentence('messageformat.explained.text.too_much', 'There is more in it than a message may have.');
}

/** It is said of a message that is too long, or has too many parts within each other. */
export function explainedTextSplit(): said.Sentence {
    return new said.Sentence('messageformat.explained.text.split', 'Make several messages of it.');
}

/** It is said of a message that cannot be read. */
export function explainedTextUnwritten(): said.Sentence {
    return new said.Sentence('messageformat.explained.text.unwritten', 'Nothing is written of it.');
}

/** The place is the byte the detail names, a sentence beside this one. */
export function explainedTextCorrect(): said.Sentence {
    return new said.Sentence('messageformat.explained.text.correct', 'Correct the message there.');
}

/** `Plural-Forms` is the name of the header. A catalog holds the messages of a program in one language. */
export function explainedHeaderWhat(): said.Sentence {
    return new said.Sentence('messageformat.explained.header.what', 'The Plural-Forms header of the catalog cannot be read.');
}

/** gettext is the name of the program that reads the catalog, and a form is one a word takes for a count. */
export function explainedHeaderMeans(): said.Sentence {
    return new said.Sentence('messageformat.explained.header.means', 'gettext would take another form for some counts than the header means.');
}

/** The place is the byte the detail names, a sentence beside this one. */
export function explainedHeaderTodo(): said.Sentence {
    return new said.Sentence('messageformat.explained.header.todo', 'Correct the header there.');
}

/** `Plural-Forms` is the name of the header the expression is in, which says which form of a word a count takes. */
export function explainedEvaluationWhat(): said.Sentence {
    return new said.Sentence('messageformat.explained.evaluation.what', 'The Plural-Forms expression has no value for a count.');
}

/** gettext is the name of the program that reads the catalog, and a form is one a word takes for a count. */
export function explainedEvaluationMeans(): said.Sentence {
    return new said.Sentence('messageformat.explained.evaluation.means', 'gettext shows the first form for that count.');
}

/** The header is `Plural-Forms`, of a catalog of gettext. */
export function explainedEvaluationTodo(): said.Sentence {
    return new said.Sentence('messageformat.explained.evaluation.todo', 'Correct the expression of the header.');
}

/** A pseudo-localised message is written with accents, brackets and more length, for whoever tests a program. */
export function explainedPseudoWhat(): said.Sentence {
    return new said.Sentence('messageformat.explained.pseudo.what', 'A message could not be written as a pseudo-localised one.');
}

/** The message is one written with accents, brackets and more length. */
export function explainedPseudoLonger(): said.Sentence {
    return new said.Sentence('messageformat.explained.pseudo.longer', 'What would be written is longer than a message that is read.');
}

/** The share is by how much a message is made longer. */
export function explainedPseudoShorten(): said.Sentence {
    return new said.Sentence('messageformat.explained.pseudo.shorten', 'Lengthen it by a smaller share, or make several messages of it.');
}

/** The message is a text in which a program puts values. */
export function explainedPseudoCorrect(): said.Sentence {
    return new said.Sentence('messageformat.explained.pseudo.correct', 'Correct the message.');
}

/** The ranges are parts of the text that stay as they are, each from one byte to another. */
export function explainedPseudoOrder(): said.Sentence {
    return new said.Sentence('messageformat.explained.pseudo.order', 'Give the ranges in order, as bytes of the text, each around whole characters.');
}

/** The options are how much longer a message is made, and the brackets around it. */
export function explainedPseudoOptions(): said.Sentence {
    return new said.Sentence('messageformat.explained.pseudo.options', 'No message is written with these options.');
}

/** The share is by how much a message is made longer, and the brackets are around it. */
export function explainedPseudoBounds(): said.Sentence {
    return new said.Sentence('messageformat.explained.pseudo.bounds', 'Give a share and brackets within their bounds, and brackets without a character a message gives a meaning.');
}
