import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    AcceptLanguage,
    Range,
    Spelling,
    Tag,
    TagError,
    fallbacks,
    filter,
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
    'likely',
];

const SPELLINGS: Readonly<Record<string, Spelling>> = {
    posix: Spelling.POSIX,
    android: Spelling.ANDROID,
    underscored: Spelling.UNDERSCORED,
};

/** What this package answers for the `input` of a vector: an answer for each text, under it. */
export function answer(input: Fields): unknown {
    const { available, spelling, ...rest } = fields(input, [...ASKED, 'available', 'spelling']);
    const tags = list(available).map((tag) => Tag.parse(text(tag)));
    const [asked, given] = Object.entries(rest)[0] ?? [];
    const each = (answer: (text: string) => unknown) =>
        Object.fromEntries(list(given).map((one) => [text(one), refused(() => answer(text(one)))]));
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
            return each((one) => {
                const accept = AcceptLanguage.read(one);
                return {
                    ranges: accept.ranges.map(String),
                    refused: accept.refused.map(String),
                    lookup: accept.lookup(tags)?.text ?? null,
                };
            });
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
        case 'likely':
            return each(likelyOf);
        default:
            throw new TypeError('the vector asks nothing');
    }
}

/** The system the vector names beside what it asks. */
function spelledBy(name: unknown): Spelling {
    const spelling = SPELLINGS[text(name)];
    if (spelling === undefined) {
        throw new TypeError(`${text(name)} is no spelling`);
    }
    return spelling;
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
