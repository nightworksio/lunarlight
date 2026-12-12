/**
 * Translated messages in ICU's MessageFormat 1 and Unicode's MessageFormat 2, with CLDR's plural
 * rules, and gettext's `Plural-Forms`, as the Rust crate `lunarlight-messageformat` answers them.
 *
 * - {@link Message.parse} reads `mf2` or `mf1` and throws an {@link Unreadable} with every error,
 *   each its kind and its place in bytes of UTF-8. A message has its {@link Message.arguments},
 *   what to {@link Message.check} for a locale, and what to {@link Message.compare} with the source
 *   it translates.
 * - A {@link Formatter} always answers: what could not be written is its source in braces, and the
 *   {@link Formatted} has its text, its parts and its errors. The application's own functions are
 *   one function, given the name and what it is called with.
 * - {@link PluralRules} gives the cardinal or ordinal category of a number in a locale, and CLDR's
 *   samples of the numbers each category is for.
 * - {@link PluralForms} reads the `Plural-Forms` of a PO header within bounds, evaluates it as
 *   gettext does, and holds it against CLDR's categories for a locale.
 *
 * Every error explains itself as a problem of `@nightworksio/lunarlight-problem`. The Rust crate
 * and the PHP extension answer the same cases, in `vectors/messageformat/`.
 */

export { type Finding, type FindingKind } from './checker.ts';
export {
    type ErrorKind,
    type EvaluationKind,
    type FormsError,
    type FormsErrorKind,
    MessageError,
    Unevaluable,
    Unreadable,
} from './error.ts';
export { type FormFinding, type FormMapping } from './forms.ts';
export { Formatted, Formatter, type FormatterOptions } from './formatter.ts';
export {
    type Answer,
    type Call,
    type Direction,
    type FunctionErrorKind,
    type Functions,
    type Operand,
    type Value,
} from './function.ts';
export { Message, type Syntax } from './message.ts';
export { type Argument, type ArgumentKind } from './needs.ts';
export { MessageNumber } from './number.ts';
export { type Category, type Sample, type Samples } from './plural.ts';
export { PluralForms } from './plural-forms.ts';
export { PluralRules } from './rules.ts';
export { type FormattedPart } from './writing.ts';
