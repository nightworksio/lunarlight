/**
 * Language tags, and the best match between the languages someone asked for and the ones there are.
 *
 * - {@link Tag} reads a language tag as RFC 5646 (BCP 47) defines it. {@link Tag.canonical} gives
 *   the one form of the tags that mean the same, and {@link Tag.validate} asks the IANA registry
 *   whether its subtags exist.
 * - {@link lookup} chooses one tag for a list of {@link Range}s, and {@link filter} all that match
 *   (RFC 4647). {@link fallbacks} is where to look for a text that may not be translated, and
 *   {@link shortened} the texts a lookup tries for one range.
 * - {@link AcceptLanguage} reads the header, which a stranger wrote.
 * - {@link Spelling} reads a language as another system writes it, such as `pt_BR` in a POSIX
 *   locale or `pt-rBR` in an Android resource, and writes a tag back the same way, or says that it
 *   cannot. {@link Spelling.readAny} reads a name in whichever of them wrote it, and says which.
 * - {@link Tag.maximize} adds the script and region a tag leaves out, as CLDR finds them likely,
 *   and {@link Tag.minimize} takes away what it would add.
 * - {@link Tag.englishName} and {@link Tag.ownName} are what CLDR calls a language in English and
 *   in that language, and {@link Tag.named} the language a name is of, matched without case or
 *   accents.
 * - {@link Tag.direction} is which way a language is written, from its script, and
 *   {@link isIso6391} whether a code is one of ISO 639-1's.
 * - {@link Tag.addressing} is the words a language addresses its reader with, formally and
 *   informally, and {@link AddressWords.marks} where a text has them.
 *
 * The data is the IANA registry, and CLDR's likely subtags, scripts, aliases and names of
 * languages. The words of address are closed classes of eleven grammars, found by the Unicode
 * crate's tables of what a word is made of and of each capital's small letter. The Rust crate and
 * the PHP extension answer the same cases, in `vectors/locale/`.
 */

export { type Kind, TagError } from './error.ts';
export { AcceptLanguage } from './accept.ts';
export {
    type Address,
    type AddressMark,
    type AddressWord,
    AddressWords,
    type Addressing,
} from './address.ts';
export { Range, fallbacks, filter, lookup, shortened } from './range.ts';
export { Spelling, type System } from './spelling.ts';
export { isIso6391 } from './registry.ts';
export { type Direction, Tag } from './tag.ts';
