/**
 * The JSON-LD a web page holds, read within bounds as a browser finds it, and written so that it
 * cannot close its element, as the Rust crate `lunarlight-jsonld` reads and writes it.
 *
 * A page says what it is about in `<script type="application/ld+json">` blocks: a recipe, a
 * product, an organisation, a podcast's episode, as schema.org names them. A reader of a
 * stranger's page has to find those blocks where a browser finds them, take the ones a careless
 * writer broke without losing the rest, and find each thing a block describes however the block is
 * laid out. A writer has to put data there that no value of it can end early.
 *
 * - {@link read} finds every block through an HTML reader that reads a page as the `xml` crate's
 *   does, so a block ends where a browser ends it: at its first `</script`, but for one that
 *   closes a `<script` written after a `<!--` in it. A `</script` written inside one of its
 *   strings so breaks it, and it is skipped. A block's text has the references HTML writes read,
 *   as some writers escape it, and a carriage return, a line feed or a tab written as it is inside
 *   one of its strings is taken as its escape, as writers leave them there. The page is read
 *   within the {@link Limits} of its {@link Options}: one of more bytes than they read is not
 *   read at all, and where one is too deep, or ends inside a tag, the {@link Page} says where
 *   reading stopped and keeps every block before it.
 * - {@link Page.data} reads each block as JSON, through `json`, within the limits of the options,
 *   and lists the ones that are not JSON. Its {@link Data.nodes} are the things the blocks
 *   describe: every object reached from a block's own value through arrays and `@graph`, which are
 *   flattened, and through the values of other members, each of which is a step deeper, to the
 *   depth the options allow. What `@context` holds is no node.
 * - {@link Node.is} matches a node's `@type` whether it is a string or an array of them, and
 *   whether it names a type by its name alone or by its full IRI in one of the vocabularies the
 *   options name, schema.org's by default: `Recipe`, `["Thing", "Recipe"]` and
 *   `https://schema.org/Recipe` are each a recipe.
 * - {@link readDuration} reads an ISO 8601 duration, such as a recipe's `PT1H30M` or an episode's
 *   `PT1H2M3.5S`, as a length of time in nanoseconds, a bigint, and {@link writeDuration} writes
 *   one so.
 * - {@link script} and {@link scriptText} write a JSON text into a script element with every `<`
 *   escaped, so that nothing in the data can close the element or open a comment in it.
 *
 * What a node of a given type holds, a recipe's ingredients or a product's offers, is the caller's
 * to read from its JSON: this reads JSON-LD as data in a page, not as a graph a JSON-LD processor
 * expands, and no `@context` is fetched or applied.
 *
 * Nothing here fails on a page: a block that is not JSON is skipped and named, and a page cut
 * short keeps what came before the cut. Time and memory are linear in the page, times the depth of
 * its HTML, and the limits bound both. Nothing a block says is shown when a page, a block, its data
 * or a node is logged.
 */

export { Data, Node } from './data.ts';
export {
    DURATION_KINDS,
    DurationError,
    type DurationKind,
    MOST_SECONDS,
    durationSays,
    readDuration,
    writeDuration,
} from './duration.ts';
export { DEPTH, HTML_DEPTH, Limits, PAGE_BYTES } from './limits.ts';
export { Options, VOCABULARIES } from './options.ts';
export { Block, Page, TYPE, read } from './page.ts';
export { script, scriptText } from './script.ts';
export { PageStop, STOP_KINDS, type StopKind, stopSays } from './stop.ts';
// A block's JSON is refused with the json package's own error, so that a caller reads it as it
// reads a refusal of any JSON.
export { JsonError } from '@nightworksio/lunarlight-json';
