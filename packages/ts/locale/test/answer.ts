import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    AcceptLanguage,
    Range,
    Spelling,
    Tag,
    TagError,
    fallbacks,
    filter,
    isIso6391,
    lookup,
    shortened,
} from '../src/index.ts';

const ASKED = [
    'parse',
    'canonical',
    'validate',
    'fallbacks',
    'shortened',
    'filter',
    'lookup',
    'accept',
    'read',
    'write',
    'spelled',
    'likely',
    'names',
    'named',
    'direction',
    'iso_639_1',
];

/**
 * What this package answers for the `input` of a vector: an answer for each text, under it. Where
 * the vector says `base64`, each text is the base64 of bytes, and those are read.
 */
export function answer(input: Fields): unknown {
    const { available, spelling, base64, ...rest } = fields(input, [
        ...ASKED,
        'available',
        'spelling',
        'base64',
    ]);
    const tags = list(available).map((tag) => Tag.parse(text(tag)));
    const [asked, given] = Object.entries(rest)[0] ?? [];
    const each = (answer: (text: string) => unknown) =>
        Object.fromEntries(list(given).map((one) => [text(one), refused(() => answer(text(one)))]));
    if (base64 === true) {
        return each(fromBytes(String(asked), spelling, tags));
    }
    const listed =
        <T>(read: (text: string) => T) =>
        (texts: string) =>
            texts.split(', ').map(read);
    const ranges = listed((one) => Range.parse(one));
    switch (asked) {
        case 'parse':
            return each(parse);
        case 'canonical':
            return each(canonical);
        case 'validate':
            return each((one) => {
                Tag.parse(one).validate();
                return true;
            });
        case 'fallbacks':
            return each((one) => fallbacks(listed((tag) => Tag.parse(tag))(one)).map(String));
        case 'shortened':
            return each(shortened);
        case 'filter':
            return each((one) => filter(ranges(one), tags).map(String));
        case 'lookup':
            return each((one) => lookup(ranges(one), tags)?.text ?? null);
        case 'accept':
            return each((one) => accepted(AcceptLanguage.read(one), tags));
        case 'read':
            return each((one) => {
                const tag = spelledBy(spelling).read(one);
                return { tag: tag.text, written: spelledBy(spelling).write(tag) };
            });
        case 'write':
            return each((one) => {
                const written = spelledBy(spelling).write(Tag.parse(one));
                if (spelledBy(spelling).read(written).text !== Tag.parse(one).text) {
                    throw new Error(`${written} reads as another tag than ${one}`);
                }
                return written;
            });
        case 'spelled':
            return each((one) => told(Spelling.readAny(one), one));
        case 'likely':
            return each(likelyOf);
        case 'names':
            return each((one) => {
                const tag = Tag.parse(one);
                return { english: tag.englishName() ?? null, own: tag.ownName() ?? null };
            });
        case 'named':
            return each((one) => Tag.named(one)?.text ?? null);
        case 'direction':
            return each((one) => Tag.parse(one).direction());
        case 'iso_639_1':
            return each(isIso6391);
        default:
            throw new TypeError('the vector asks nothing');
    }
}

/** The bytes the base64 `text` stands for. */
function bytes(text: string): Uint8Array {
    return Uint8Array.from(atob(text), (character) => character.charCodeAt(0));
}

/** What is asked of bytes, each handed over as base64. */
function fromBytes(
    asked: string,
    spelling: unknown,
    tags: readonly Tag[],
): (text: string) => unknown {
    switch (asked) {
        case 'parse':
            return (one) => {
                const read = refused(() => Tag.fromBytes(bytes(one)));
                // A range is refused for its length and its bytes as a tag is.
                const kind = (read as { error?: unknown }).error;
                const range = refused(() => Range.fromBytes(bytes(one))) as { error?: unknown };
                if ((kind === 'too_long' || kind === 'not_utf8') && range.error !== kind) {
                    throw new Error(`${one} is refused otherwise as a range`);
                }
                return read instanceof Tag ? parse(read.text) : read;
            };
        case 'accept':
            return (one) => accepted(AcceptLanguage.readBytes(bytes(one)), tags);
        case 'read':
            return (one) => {
                const tag = spelledBy(spelling).readBytes(bytes(one));
                return { tag: tag.text, written: spelledBy(spelling).write(tag) };
            };
        case 'spelled':
            return (one) => told(Spelling.readAnyBytes(bytes(one)), one);
        default:
            throw new TypeError(`${asked} is not asked of bytes`);
    }
}

/** The system the vector names beside what it asks. */
function spelledBy(name: unknown): Spelling {
    const spelling = Spelling.named(text(name));
    if (spelling === undefined) {
        throw new TypeError(`${text(name)} is no spelling`);
    }
    return spelling;
}

/** The tag a text was read as, the system told, and the tag written back in it. */
function told([tag, spelling]: [Tag, Spelling], one: string): unknown {
    if (spelling.read(spelling.write(tag)).text !== tag.text) {
        throw new Error(`${one} is not read back as ${tag.text}`);
    }
    return { tag: tag.text, spelling: spelling.system, written: spelling.write(tag) };
}

/** What a header asks for and refuses, and what it chooses of `tags`. */
function accepted(accept: AcceptLanguage, tags: readonly Tag[]): unknown {
    return {
        ranges: accept.ranges.map(String),
        refused: accept.refused.map(String),
        lookup: accept.lookup(tags)?.text ?? null,
    };
}

/** The answer, or the kind of the error it is refused with. */
function refused(answer: () => unknown): unknown {
    try {
        return answer();
    } catch (error) {
        if (error instanceof TagError) {
            return { error: error.kind };
        }
        throw error;
    }
}

/** The tag with what CLDR finds likely added, and taken away. Each comes back from the other. */
function likelyOf(one: string): unknown {
    const tag = Tag.parse(one);
    const max = refused(() => tag.maximize());
    const min = refused(() => tag.minimize());
    if (max instanceof Tag && min instanceof Tag) {
        if (min.maximize().text !== max.text || max.minimize().text !== min.text) {
            throw new Error(`${one} does not come back from its own likely subtags`);
        }
    }
    const either = (answer: unknown) => (answer instanceof Tag ? answer.text : answer);
    return { maximize: either(max), minimize: either(min) };
}

function parse(one: string): unknown {
    const tag = Tag.parse(one);
    if (Tag.parse(tag.text).text !== tag.text) {
        throw new Error(`${one} reads as another tag the second time`);
    }
    const parts = {
        tag: tag.text,
        language: tag.language,
        extlang: tag.extlang,
        script: tag.script,
        region: tag.region,
        variants: tag.variants.length === 0 ? undefined : tag.variants,
        extensions: tag.extensions,
        private_use: tag.privateUse,
    };
    return Object.fromEntries(Object.entries(parts).filter(([, part]) => part !== undefined));
}

function canonical(one: string): unknown {
    const tag = Tag.parse(one).canonical();
    if (tag.canonical().text !== tag.text) {
        throw new Error(`the canonical form of ${one} is not canonical`);
    }
    return tag.text;
}
