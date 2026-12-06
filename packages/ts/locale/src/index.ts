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
 *   cannot.
 * - {@link Tag.maximize} adds the script and region a tag leaves out, as CLDR finds them likely,
 *   and {@link Tag.minimize} takes away what it would add.
 *
 * The data is the IANA registry, and CLDR's likely subtags and aliases. The Rust and PHP implementations answer the same cases, in
 * `vectors/locale/`.
 */

export { type Kind, LONGEST, TagError } from './error.ts';
export { AcceptLanguage } from './accept.ts';
export { Range, fallbacks, filter, lookup, shortened } from './range.ts';
export { Spelling, type System } from './spelling.ts';
export { Tag } from './tag.ts';
