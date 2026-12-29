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
 *   given by their names, each a {@link MessageFunction} that formats and selects, or a function
 *   that only formats; one fails with a {@link FunctionError} of MF2's five kinds.
 * - {@link PluralRules} gives the cardinal or ordinal category of a number in a locale, and CLDR's
 *   samples of the numbers each category is for.
 * - {@link PluralForms} reads the `Plural-Forms` of a PO header within bounds, evaluates it as
 *   gettext does, and holds it against CLDR's categories for a locale.
 * - A {@link Pseudo} writes a message as a pseudo-localised one of the same syntax: its letters
 *   accented, each text lengthened and all it says in brackets. It refuses options past their
 *   bounds, and a message it would write too long, with a {@link PseudoRefused} of its kind. A
 *   plain message of Laravel it writes segment by segment, with its conditions and names.
 *
 * Every error explains itself as a problem of `@nightworksio/lunarlight-problem`. The Rust crate
 * and the PHP extension answer the same cases, in `vectors/messageformat/`.
 */

export { type Finding, type FindingKind } from './checker.ts';
export {
    type ErrorKind,
    type EvaluationKind,
    type Expected,
    type FormsError,
    type FormsErrorKind,
    FunctionError,
    type FunctionErrorKind,
    MessageError,
    type PluralFormsExpected,
    Unevaluable,
    Unreadable,
} from './error.ts';
export { type FormFinding, type FormMapping } from './forms.ts';
export { Formatted, Formatter, type FormatterOptions } from './formatter.ts';
export {
    type Answer,
    type AnswerOption,
    type Call,
    type Direction,
    type FormatFunction,
    type Functions,
    type Input,
    type MessageFunction,
    type Selection,
    type Value,
} from './function.ts';
export { Message, type Syntax } from './message.ts';
export { type Argument, type ArgumentKind } from './needs.ts';
export { MessageNumber } from './number.ts';
export { type Category, type Sample, type Samples } from './plural.ts';
export { PluralForms } from './plural-forms.ts';
export { Pseudo, type PseudoPreset, PseudoRefused, type PseudoRefusedKind } from './pseudo.ts';
export { PluralRules } from './rules.ts';
export { type FormattedPart } from './writing.ts';
