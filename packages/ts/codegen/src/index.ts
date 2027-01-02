/**
 * What a code generator writes for each language it writes, as the Rust crate `lunarlight-codegen`
 * writes it, for Rust, TypeScript, PHP and Python:
 *
 * - {@link cased}, which is `@nightworksio/lunarlight-named`'s, beside its `words`: a name split
 *   into words and joined in any {@link Casing}, by one rule for acronyms and digits.
 * - {@link reserved}, {@link isReserved}, {@link unreserved} and {@link identifier}: the words a
 *   name cannot be in each {@link Place}, each list cited, and a name kept clear of them.
 * - {@link Scope}: the names of one scope, each of its own. A name that is taken is numbered as the
 *   generator numbers one, or thrown as a typed {@link Unnamed}: a text that gives no name, two
 *   sources that give one, a word the language keeps.
 * - {@link literal}: a string literal that reads back as exactly its text, in a {@link Style}
 *   where the language leaves a choice.
 * - {@link property}: a property's name as TypeScript writes one, bare where that is the same name
 *   and quoted where it is not, and `__proto__` where it is a name and nothing else.
 * - {@link Writer}: lines indented by an {@link Indent}, with doc comments and comments in the form
 *   of each language, which nothing in their text can end early.
 * - {@link inert} and {@link span}: a text from anywhere written for a doc comment so that it
 *   stays plain text to whatever reads one, with no block rustdoc or `doctest` runs, no tag, no
 *   link and no HTML; and one written as inline code that its own backticks cannot end.
 * - {@link Generator}: the types of a client, written from the model of a JSON Schema with the
 *   pieces above, a {@link File} for each type, a field that may be left out told apart from one
 *   that may be null in each language, and no file kept that the language's grammar does not read.
 * - {@link names} and {@link objects}, for what writes a client beside those types: the name each
 *   type of the model is written by in a language, and the objects a value of one may be.
 * - {@link Opened}: which parts of a model the generator opens to a value the schema does not say
 *   yet, for what reads a value by the model, as a client in TypeScript does.
 * - {@link WIDTHS}: each `format` that names how wide a whole number is, with the Rust type a number
 *   of it is held in.
 */

export { CASINGS, type Casing, cased } from '@nightworksio/lunarlight-named';

export { inert, span } from './doc.ts';
export { GENERATED, HalfCharacter, type Language, LANGUAGES } from './escape.ts';
export {
    Collided,
    type Collision,
    type File,
    Generator,
    type Options,
    Shown,
    Unread,
    Unwritten,
} from './generate.ts';
export { names, objects } from './generate/objects.ts';
export { Opened } from './generate/opened.ts';
export { type Width, WIDTHS } from './generate/width.ts';
export { literal, type Quote, type Style } from './literal.ts';
export { property } from './property.ts';
export { identifier, isReserved, PLACES, type Place, reserved, unreserved } from './reserved.ts';
export { type Named, type Refusal, Scope, type ScopeOptions, Unnamed } from './scope.ts';
export { type Indent, indentOf, Writer } from './writer.ts';
