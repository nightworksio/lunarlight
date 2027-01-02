// A credential under its key, in text that is not parsed.
//
// The same keys as in JSON, so that a document and the line it was logged on lose the same values.
// What differs is how sure the text is of being a key and a value at all, and each way of writing
// one is asked for as much proof as prose and source code make necessary:
//
// - a quoted value, `password: "…"`, is a value, quotes and escapes of any depth included;
// - a quoted key, `"pin":1234`, is JSON, and whatever is under it goes, but for `true`, `false` and
//   `null`, which hold no credential. A number, as a PIN or an account number is, and a list or an
//   object that closes on its line, go as the marker between the key's own quotes,
//   `"pin":"[REDACTED]"`, so that the JSON is still JSON;
// - `token=…` with no spaces is a setting, a query or a form wherever it is. In a query, a quote and
//   `;` end the value too. Elsewhere a space, `&` and the quote of a string it is in end it, and
//   under a key spelled as nobody spells a word (`DB_PASSWORD`) only the end of the line, `&`, that
//   quote or the next `name=` does;
// - `token%3D…` and `token\u003d…` are a query within a URL or a JSON string, read as a query is;
// - `password: …` may be a sentence. It is a value where it is one word, or where the word reads as
//   a random one, or where the key is spelled as nobody spells a word (`api_key`, `X-Api-Key`);
// - `Authorization: …` is a scheme and what it takes, and both go, whatever the scheme is;
// - `--password …` may be a sentence about a flag, as `flags.ts` reads it;
// - `<password>…</password>` is a value where the element ends, as `tags.ts` reads it;
// - a value may go on past its line, as a block, a here-document and a string left open do. Each key
//   is told with where its value starts, and `beyond.ts` says last how far the value goes.
//
// It is read once, from the front, and `scan.ts` says what keeps that linear.

import { append, lossy, lower } from '@nightworksio/lunarlight-shared';

import { anyOf, has, members, noneOf } from './bytes.ts';
import { Flags } from './flags.ts';
import { type Entry, isAccount, isSetting, meansOtherwise } from './keys.ts';
import { type Site, hereIn, lastHere, propertiesAt, withheldOf } from './opener.ts';
import { Pattern } from './pattern.ts';
import {
    MOST_LOOK,
    type Range,
    back,
    balanced,
    closing,
    isApart,
    opening,
    run,
    window,
} from './scan.ts';
import { isNamed } from './spared.ts';
import { Tags } from './tags.ts';
import {
    type Found,
    MOST_KEY_BYTES,
    SHORTEST_PASSWORD,
    isName,
    isRandom,
    isReal,
    isSpace,
    isWord,
    lookup,
    startsSetting,
    word,
} from './values.ts';

/**
 * A list or an object that holds something, and is no place for a value and no block of source
 * code: a string or a name with a value comes first.
 */
export const NESTED: string = String.raw`^[\[{][\[{ \t]*(?:\\*["']|:?[A-Za-z0-9_.-]+[:=])`;

/** The setting after one that has no value. What begins a value, with nothing of it left, gives it none. */
export const NEXT = '^[A-Za-z0-9_.-]+=(?:[^= \\t`<]|[`<]+[^`<({\\[])';

/** A number as JSON writes one, which goes as a quoted marker after a quoted key. */
export const NUMBER: string = String.raw`^-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?$`;

/**
 * The values JSON writes that are no text and no number, and so hold no credential: left as they
 * are after a quoted key.
 */
export const LITERALS: readonly string[] = ['true', 'false', 'null'];

/**
 * What says that the value is the lines below: the header of a block scalar in YAML (1.2.2, 8.1.1),
 * with the tag and the anchor that may stand before it, in either order (6.9), and up to the sign of
 * the comment that may follow it, which blanks part from it (6.6).
 *
 * The indicators after the sign are read wider than YAML has them, as `|0` is, and so are the signs
 * of a tag and an anchor: what is none to a reader of YAML is no reason to show what is below it.
 */
export const BELOW: string = String.raw`^(?:![^ \t]*[ \t]+(?:&[^ \t]+[ \t]+)?|&[^ \t]+[ \t]+(?:![^ \t]*[ \t]+)?)?[|>][+0-9-]{0,2}(?:$|[ \t]+#)`;

/** An `=` as a URL within a query writes it, and as JSON does, in lower case. */
export const ESCAPED_EQUALS: readonly string[] = ['%3d', String.raw`\u003d`];

/** An `&` as a URL within a query writes it, in lower case, which ends a value as `&` does. */
export const ESCAPED_AMPERSAND = '%26';

/**
 * Schemes that take one word. Such a word may end in `=`, which is no parameter whose value is the
 * quote after it.
 */
export const ONE_WORD: readonly string[] = [
    'basic',
    'bearer',
    'negotiate',
    'ntlm',
    'apikey',
    'dpop',
];

/** The other schemes that are known for one. */
export const SCHEMES: readonly string[] = ['token', 'digest', 'aws4-hmac-sha256'];

/** Keys that are words of a language as well. `Het dek: geverfd` is a sentence. */
export const WORDS: readonly string[] = ['kek', 'dek'];

/** The fewest characters a key that encrypts another is written with: 16 bytes. */
export const SHORTEST_KEY = 16;

/** What an assignment in source code ends with, and what is in one that calls something. */
export const SOURCE_ENDS = ';';
export const SOURCE = '([{$';

const nested = new Pattern(NESTED);
const next = new Pattern(NEXT);
const below = new Pattern(BELOW);
const number = new Pattern(NUMBER);

const isBackslash = anyOf('\\');
const isQuote = anyOf('"\'');
const isLetter = members((byte) => /[A-Za-z]/.test(String.fromCodePoint(byte)));
const isClosing = anyOf(String.raw`\"']`);
const isSign = anyOf('<-=:%\\');
const isQuery = anyOf('?&');
/** What a line is passed over by: no sign, and nothing that is asked of what is before one. */
const isUnmarked = noneOf(String.raw`<-=:%\?&"'`);
const isDouble = anyOf('"');
const isSingle = anyOf("'");
const isBeforeSingle = noneOf("'");
const isEscapeSign = anyOf('%\\');
/** What may be after the last word of a value and is no part of it. */
const isAround = anyOf(' \t"\'`\\,;)]}');
const isOfFlag = members((byte) => /[A-Za-z0-9_-]/.test(String.fromCodePoint(byte)));
const isOpening = anyOf('[{');
const isOperator = anyOf(':=>');
const isMargin = anyOf(' -?:"\'');
const isEscape = anyOf('"\'nrt\\');
const isListed = noneOf(' \t,}]"\'\\');
const isQueried = noneOf(' \t&;"\'\\');
const isSetByte = noneOf(' \t&;\\');
const isEscapedValue = noneOf(' \t&;"\'\\%');
const isPairName = noneOf(' \t=;"\'');
const isPairValue = noneOf(' \t;"\'');
const isParameterName = members((byte) => isName(byte) || byte === 0x2a);
const isParameterValue = noneOf(' \t"\'\\,');
const isUnquoted = noneOf('"');
const isHash = anyOf('#');
/** What a tag and an anchor each begin with. */
const isProperty = anyOf('!&');
const isSeparator = anyOf(', \t');
const isKeySign = anyOf(':=');
const isEnding = anyOf(',;)}]');
const isKeyQuote = anyOf('"\'\\');
const isKeyBody = members((byte) => /[A-Za-z0-9+/=_-]/.test(String.fromCodePoint(byte)));
const isSourceEnd = anyOf(SOURCE_ENDS);
const isSource = anyOf(SOURCE);
const isNothing = anyOf('');

/**
 * A key of a credential, and where what it is given starts: a value that may go on past the line it
 * starts on, which `beyond.ts` tells once every match of the line is known.
 */
export interface Opener {
    readonly key: number;
    /** Where what follows the separator starts, a tag and an anchor included. */
    readonly at: number;
    /** How what it is given is written, which says how a here-document there ends. */
    readonly form: Form;
    /**
     * How far the key is from the margin, where it is the first thing on its line: then the lines
     * further in than it may be its value.
     */
    readonly indent?: number | undefined;
    /** Whether the header of a block follows it. */
    readonly header?: boolean;
    /** Whether a tag or an anchor may stand before what follows it. */
    readonly tagged?: boolean;
    /** How far from there a word ends that begins as one of them does, and is a key of its own. */
    readonly stop?: number | undefined;
}

/**
 * What is between a key and what it is given: a flag's blank, nothing but a sign, a sign with a blank
 * on either side, or the `:` of YAML.
 */
export type Form = 'flag' | 'joined' | 'spaced' | 'yaml';

/** What a here-document at a value of `form` is read by, where the line's `last` one starts there. */
export function siteOf(form: Form, ends: boolean, last: number, hasBlank = true): Site {
    const isSpaced = form === 'spaced' || (form === 'yaml' && hasBlank);
    const spaced = isSpaced ? 'blank' : undefined;
    return { after: form === 'flag' ? form : spaced, ends, last };
}

/** Where a piece of a line stands in it. */
export interface Place {
    /** Whether it is the start of the line. */
    readonly starts: boolean;
    /** Whether the line ends where it does, and no marker follows. */
    readonly ends: boolean;
}

/** What a separator or a flag says of what follows it. */
export interface Read {
    readonly found: readonly (Found | undefined)[];
    readonly opener?: Opener | undefined;
}

/** How a key and its separator are written, which says what is under it. */
interface Written {
    readonly as:
        /** `"key":` or `[key] =>`: whatever follows is its value. */
        | 'quoted'
        /** `key=`, with no space. */
        | 'joined'
        /** `key:`. */
        | 'colon'
        /** `key = `. */
        | 'assigned';
    /**
     * Whether a colon is sure to have a value after it, where no sentence is written so, and whether
     * `key=` outside a query has the words after it too, as a passphrase is written.
     */
    readonly sure: boolean;
    /** What is before the key on its line that says where its value ends. */
    readonly behind: Behind;
}

/**
 * What is before a key on its line that says where its value ends: a `?` or an `&`, which puts it
 * in a query, and a quote of either kind, which may begin a string it is written in.
 */
interface Behind {
    readonly query: boolean;
    readonly double: boolean;
    readonly single: boolean;
    /** Whether an apostrophe before the key is open, which the next one may close. */
    readonly apostrophe: boolean;
}

/** Whether `byte` is a quote that ends the string a key with `behind` it may be in. */
function endsString({ double, single }: Behind, byte: number | undefined): boolean {
    return (double && isDouble(byte)) || (single && isSingle(byte));
}

/**
 * Where in `line`, a piece of one that stands at `place`, there is a value under one of `keys`, and
 * which, and each key whose value may go on past the line. A name under one of `references` is no
 * value.
 */
export function fieldsIn(
    line: Uint8Array,
    keys: readonly Entry[],
    references: readonly Entry[] | undefined,
    place: Place,
): { found: Found[]; openers: Opener[] } {
    const found: Found[] = [];
    const openers: Opener[] = [];
    let answered = 0;
    let ending: readonly number[] = [];
    let apostrophe = false;
    const tags = new Tags(line, keys, references);
    const last = lastHere(line);
    const flags = new Flags(line, keys, references, { ends: place.ends, last });
    const takes = (at: number) =>
        has(line, '-', at) && flags.read(at).some((read) => read.found.length > 0);
    // Whether a query has begun, which every key after it is in, and whether a quote of each kind
    // has been read.
    let query = false;
    let double = false;
    let single = false;
    /** What is said by the sign at `at`: of a flag, of an escape, or of the separator of a key. */
    const readsAt = (at: number): readonly Read[] => {
        if (has(line, '-', at)) {
            return flags.read(at);
        }
        if (isEscapeSign(line[at])) {
            return [{ found: [escaped(line, at, keys, references)] }];
        }
        const around = { ...place, last, takes };
        const behind = { query, double, single, apostrophe };
        return [separated(line, at, keys, references, around, behind)];
    };
    for (
        let at = run(line, isUnmarked, 0);
        at !== line.length;
        at = run(line, isUnmarked, at + 1)
    ) {
        const byte = line[at];
        apostrophe = apostrophe !== isSingle(byte);
        if (!isSign(byte)) {
            query ||= isQuery(byte);
            double ||= isDouble(byte);
            single ||= isSingle(byte);
            continue;
        }
        if (has(line, '<', at)) {
            append(found, tags.read(at));
            continue;
        }
        // What is written within a value that goes is gone with it, but a flag or the sign of a key
        // that it ends in has what is after it for its own value.
        if (at < answered && !ending.includes(at)) {
            continue;
        }
        const reads = readsAt(at);
        append(
            openers,
            reads.flatMap(({ opener }) => (opener ? [opener] : [])),
        );
        for (const value of reads.flatMap((read) => read.found)) {
            if (value) {
                const [first, rest] = partsOf(line, value);
                answered = rest?.value[0] ?? first.value[1];
                ending = endingOf(line, [value.value[0], answered]);
                append(
                    found,
                    [first, rest].flatMap((one) =>
                        one && one.value[0] < one.value[1] ? [one] : [],
                    ),
                );
            }
        }
    }
    append(found, tags.unfinished());
    return { found, openers };
}

/**
 * Where the last word of the value that is there starts, which may be a flag, and its last byte is, which
 * may be the sign of a key. Not where a quote ends the value and the line, or a mark of a list does after
 * it: it is a part of a text. Before a blank the quote may as well begin one.
 */
function endingOf(line: Uint8Array, [start, end]: Range): readonly number[] {
    const last = back(line, isAround, end, start);
    const flag = back(line, isOfFlag, last, start);
    const close = run(line, isBackslash, end);
    const next = line[close + 1];
    const isText = isQuote(line[close]) && isApart(next) && !isSpace(next);
    return isText ? [flag] : [flag, last - 1];
}

/**
 * `found`, or what of it is on either side of the first single quote that a backslash is before, where
 * it is between single quotes. A shell has the value end there, and another language does not: all of
 * it goes but for the two signs, which are left for both to be read by, and the keys after it are
 * looked for.
 */
function partsOf(line: Uint8Array, found: Found): readonly [Found, Found?] {
    const [start, end] = found.value;
    const at = isSingle(line[start - 1]) ? run(line, isBeforeSingle, start, end) : end;
    const before = back(line, isBackslash, at, start);
    return at === end || before === at
        ? [found]
        : [
              { ...found, value: [start, before] },
              { ...found, value: [at + 1, end] },
          ];
}

/** What is said by the separator at `at`, where the name of a key is before it. */
function separated(
    line: Uint8Array,
    at: number,
    keys: readonly Entry[],
    references: readonly Entry[] | undefined,
    place: Place & { readonly last: number; readonly takes: (at: number) => boolean },
    behind: Behind,
): Read {
    const isAssigned = has(line, '=', at) && !has(line, '=>', at);
    const hasColon = has(line, ':', at) && !has(line, ':=', at);
    const separator = at + (isAssigned || hasColon ? 1 : 2);
    // A name, what closes it, and spaces. None of them is a separator, so this look ends at the
    // separator before this one.
    const closed = back(line, isSpace, at);
    const end = back(line, isClosing, closed);
    const start = back(line, isName, end);
    const [key, name] = keyAt(line, [start, end], keys) ?? [];
    if (key === undefined || name === undefined) {
        return { found: [] };
    }
    const from = run(line, isSpace, separator);
    // Whether a blank is after the sign.
    const hasBlank = from > separator;
    const spaced = closed < at || hasBlank;
    const written = writtenAs(end < closed && !isAssigned, hasColon, spaced, name, behind);
    const plain: Form = hasBlank ? 'spaced' : 'joined';
    const form: Form = hasColon ? 'yaml' : plain;
    const indent = place.starts ? indentOf(line, start) : undefined;
    const header = hasColon && indent !== undefined && isHeader(line.subarray(from), place.ends);
    // With no blank before it, what looks like a tag begins the value, and may hold another key.
    const tagged = header || (hasColon && hasBlank);
    const isKeyed = (end: number) => endsInName(line, end, keys);
    const {
        words,
        at: first,
        stop,
    } = tagged
        ? propertiesAt(line, from, { ends: place.ends, isBlock: header }, isKeyed)
        : { words: [], at: from };
    // A word between the key and its value is a tag or an anchor, or a password that looks like one. One
    // that ends in the sign of a key is no name for an anchor, and goes. Of one that is a key its sign
    // is left, and what is after that is the key's.
    const isSure = written.as === 'quoted' || written.sure;
    const stopped: readonly Range[] = stop === undefined ? [] : [[first + 1, stop - 1]];
    const given = [...words, ...stopped]
        .filter((value) => isReal(line, value))
        .filter((value) => isSure || isKeySign(line[value[1] - 1]) || isRandom(line, value))
        .map((value): Found => ({ key, value }));
    // Before a flag that takes one, what looks like a tag or an anchor is the value: the name of the
    // command, or a password.
    const isCommand = first > from && place.takes(first);
    const opener: Opener = {
        key,
        at: from,
        form,
        indent,
        header,
        tagged: tagged && !isCommand,
        stop: stop && stop - from,
    };
    // Nothing is given here, or a note alone. What is below may be the value.
    const isNoted = hasBlank && isNote(line, first);
    if (header || first === line.length || isNoted || isCommand || stop !== undefined) {
        return { found: given, opener };
    }
    const here = hereIn(line, first, siteOf(form, place.ends, place.last, hasBlank));
    if (here) {
        const withheld = withheldOf(line, here).map((value): Found => ({ key, value }));
        return { found: [...given, ...withheld], opener };
    }
    const look = window(line, first);
    // `DB_PASSWORD= DB_HOST=localhost` sets nothing.
    const unset = isAssigned && closed === at && hasBlank && next.test(look);
    if (unset || (written.as === 'colon' && isSentence(name, look))) {
        // The name of a setting that is given a here-document may have a value before it, as in
        // `TOKEN= hunter2token=<<EOT`.
        const before = run(line, isName, first);
        const glued = has(line, '=<<', before) ? [{ key, value: [first, before] as const }] : [];
        return {
            found: [...given, ...glued],
            opener: isHash(line[first]) ? opener : undefined,
        };
    }
    const noted = hasColon ? notedAt(line, first, isKeyed) : undefined;
    if (noted) {
        return { found: [...given, { key, value: noted }], opener };
    }
    // The quote that closes a quoted key says how many strings its JSON is written in, and so where
    // the string ends that all of it is in.
    const quote = written.as === 'quoted' ? quotedBy(line, [end, closed]) : undefined;
    const level = quote && quote[1] - quote[0] - 1;
    const value = valued(line, first, written, { name, setting: isSetting(keys, name), level });
    // A name under a key of the references says where a secret lives.
    if (value === undefined || isNamed(references, name, line.subarray(...value.range))) {
        return { found: given, opener };
    }
    const found = quotedFound(line, first, { key, value: value.range }, value.whole, quote);
    return { found: [...given, found], opener };
}

/** Whether what is before the sign of a key that ends at `end` ends in the name of one of `keys`. */
function endsInName(line: Uint8Array, end: number, keys: readonly Entry[]): boolean {
    const name = back(line, isClosing, end - 1);
    return keyAt(line, [back(line, isName, name), name], keys) !== undefined;
}

/**
 * The word at `from` that ends in the sign of a key, and the `#` after it to the end of the line, which
 * is a note behind that word or the value of it: nothing says which. Where `isKeyed` says of its end
 * that the rules know that key, it is the key's.
 */
function notedAt(
    line: Uint8Array,
    from: number,
    isKeyed: (end: number) => boolean,
): Range | undefined {
    // What begins with either is read by what starts within it, and is not read for each.
    if (isOpening(line[from]) || isOperator(line[from])) {
        return undefined;
    }
    const end = run(line, isWord, from);
    const isEither =
        isKeySign(line[end - 1]) &&
        isNote(line, run(line, isSpace, end), line[from]) &&
        isReal(line, [from, end]);
    return isEither && !isKeyed(end) ? [from, line.length] : undefined;
}

/**
 * Whether `text` begins with the header of a block, where the line `ends` with it or not. A marker
 * that follows the sign makes it none: `|[REDACTED]` stood for a text that began with the sign. In a
 * comment one says nothing.
 */
export function isHeader(text: Uint8Array, ends: boolean): boolean {
    const header = below.search(text);
    return header !== undefined && (ends || has(text, '#', header.end - 1));
}

/**
 * `found`, a value at or after `from`, with the `quote` of its key where its marker has to be
 * written within it, or nothing where the value is a literal that is no secret.
 *
 * After a quoted key the text is JSON, or written as JSON is, and a marker in place of a number,
 * a list or an object would leave it neither. A value that starts past `from` is between quotes,
 * and a text. A list or an object whose bracket does not close goes on past the line, and its
 * marker is written as it is (`whole` is false). After a key that is not quoted there is no quote,
 * and `true`, `false` and `null` there are left before this, as words that mean otherwise or as no
 * value.
 */
function quotedFound(
    line: Uint8Array,
    from: number,
    found: Found,
    whole: boolean,
    quote: Range | undefined,
): Found | undefined {
    if (found.value[0] !== from) {
        return found;
    }
    const text = line.subarray(...found.value);
    if (LITERALS.includes(lossy(text))) {
        return undefined;
    }
    return quote === undefined || !(whole || number.test(text)) ? found : { ...found, quote };
}

/** Where a value is, and whether it is a list or an object that its bracket closes. */
interface Value {
    readonly range: Range;
    readonly whole: boolean;
}

/** `range` as a value that is no list or object its bracket closes. */
function plain(range: Range | undefined): Value | undefined {
    return range && { range, whole: false };
}

/**
 * The quote in `closing`, what closes a key: the backslashes that escape it and the quote, as JSON
 * within a string writes `\"`. Nothing where no quote closes the key, as in `[key] =>`.
 *
 * The quote is the last one, as in `"'pin'":` the `'` is part of the name. Of the backslashes before
 * it, only those escape it that the strings around the JSON write: one string writes `\"`, a string
 * around that `\\\"`, and so on, 1, 3, 7. The rest are backslashes of the name, written in pairs as
 * each string writes one, so in `"pin\\":` none escapes the quote.
 */
function quotedBy(line: Uint8Array, [start, end]: Range): Range | undefined {
    const quote = start + line.subarray(start, end).findLastIndex(isQuote);
    if (quote < start) {
        return undefined;
    }
    const next = quote - back(line, isBackslash, quote, start) + 1;
    // The lowest bit of `next` is one more than the escapes.
    const escapes = (next & -next) - 1;
    return [quote - escapes, quote + 1];
}

/** The value of the key called `name`, from `from` on, unless it means something else. */
function valued(
    line: Uint8Array,
    from: number,
    written: Written,
    {
        name,
        setting,
        level,
    }: { readonly name: string; readonly setting: boolean; readonly level: number | undefined },
): Value | undefined {
    const value =
        plain(isAuthorization(name) ? authorization(line, from, written) : undefined) ??
        valueAt(line, from, written, level);
    // Asked of a short value only, because what stays is read again by what starts within it. A
    // setting's value goes whatever it says, as the withholder takes it.
    const range = value?.range;
    return range &&
        !(!setting && isShort(range) && meansOtherwise(name, lossy(line.subarray(...range))))
        ? value
        : undefined;
}

function writtenAs(
    isQuoted: boolean,
    hasColon: boolean,
    spaced: boolean,
    name: string,
    behind: Behind,
): Written {
    if (isQuoted) {
        return { as: 'quoted', sure: false, behind };
    }
    if (hasColon) {
        return { as: 'colon', sure: !spaced || isSure(name), behind };
    }
    // A flag's value is one argument.
    const sure = !name.startsWith('-') && isSure(name);
    return spaced ? { as: 'assigned', sure: false, behind } : { as: 'joined', sure, behind };
}

function isShort([start, end]: Range): boolean {
    return end - start <= MOST_LOOK;
}

/**
 * Where the value is from `from` on, which follows a key and its separator, and whether it is a list
 * or an object that its bracket closes. `level` is the escapes of the quote that closes the key,
 * where one does.
 */
function valueAt(
    line: Uint8Array,
    from: number,
    written: Written,
    level: number | undefined,
): Value | undefined {
    const { apostrophe } = written.behind;
    // No string begins with more than one backtick.
    const backtick = !has(line, '``', from) && !isMarkdown(line, from, written);
    const string = opening(line, from, { apostrophe, backtick });
    if (string) {
        const [end] = closing(line, string.start, string.quote) ?? [line.length];
        return plain([string.start, end]);
    }
    if (isOpening(line[from]) && (written.as === 'quoted' || nested.test(window(line, from)))) {
        const [end, whole] = balanced(line, from, level);
        return { range: [from, end], whole };
    }
    // `token::new()`, `token == other`.
    if (isOperator(line[from])) {
        return undefined;
    }
    return plain(unlisted(line, from, written));
}

/** Whether a word between backticks is at `from`, as prose writes one after a colon. */
function isMarkdown(line: Uint8Array, from: number, { as }: Written): boolean {
    const string = as === 'colon' ? opening(line, from, { backtick: true }) : undefined;
    return string !== undefined && closing(line, string.start, string.quote) !== undefined;
}

/** Where the value is from `from` on that is neither quoted nor a list or an object. */
function unlisted(line: Uint8Array, from: number, written: Written): Range | undefined {
    switch (written.as) {
        case 'quoted': {
            const end = run(line, isListed, from);
            return end > from ? [from, end] : undefined;
        }
        case 'joined': {
            const value: Range = [from, joinedEnd(line, from, written)];
            return isReal(line, value) ? value : undefined;
        }
        case 'colon':
            return pairs(line, from) ?? wordAt(line, from, written, written.sure);
        case 'assigned':
            return wordAt(line, from, written, false);
    }
}

/** The scheme and the credentials that start at `from`, as they are in an `Authorization` header. */
function authorization(line: Uint8Array, from: number, written: Written): Range | undefined {
    const end = run(line, isName, from);
    const start = run(line, isSpace, end);
    if (start === end || !isLetter(line[from])) {
        return undefined;
    }
    const scheme = word(line, [from, end]);
    const takesOneWord = ONE_WORD.includes(scheme);
    const isKnown = takesOneWord || SCHEMES.includes(scheme);
    // `authorization=ok user=12` and `?authorization=x HTTP/1.1`.
    if (written.as === 'joined' && !isKnown) {
        return undefined;
    }
    const last =
        (takesOneWord ? undefined : parameters(line, start)) ??
        wordAt(line, start, written, isKnown || written.sure)?.[1];
    return last === undefined ? undefined : [from, last];
}

/**
 * The one word that starts at `from`, where it is a value: the last one, or `sure` to be, or random.
 * An assignment is no value where it is one of source code.
 */
function wordAt(
    line: Uint8Array,
    from: number,
    written: Written,
    sure: boolean,
): Range | undefined {
    const end = run(line, isWord, from);
    const stop = back(line, isEnding, end, from);
    const assigned = written.as === 'assigned';
    const [ends, code] = assigned ? [isSourceEnd, isSource] : [isNothing, isNothing];
    // An empty word is no value, which `isReal` says below.
    if (line.subarray(stop, end).some(ends) || window(line.subarray(0, stop), from).some(code)) {
        return undefined;
    }
    // A line is read without the spaces it ends with, so a space is always before something. In YAML
    // that is a note where a `#` begins it, and prose has one for a number, `see #12`. After a key it
    // may begin the value of that.
    const isNoted =
        written.as === 'colon' &&
        !isKeySign(line[end - 1]) &&
        isNote(line, run(line, isSpace, end), line[from]);
    const isLast = end > stop || !isSpace(line[end]) || isNoted;
    const value: Range = [from, stop];
    return (sure || isLast || isRandom(line, value)) && isReal(line, value) ? value : undefined;
}

/**
 * Whether a note is at `at`, a `#` and a blank after it. After a word that `begins` as a tag or an
 * anchor does, a `#` alone is one.
 */
function isNote(line: Uint8Array, at: number, begins?: number): boolean {
    return isHash(line[at]) && (isSpace(line[at + 1]) || isProperty(begins));
}

/**
 * Whether `name` is a word with a colon after it, and `look` goes on as a sentence would. After
 * `pass: ` a quoted value is one whatever it is, and so is a word that reads as a random one and is
 * as long as a password.
 */
function isSentence(name: string, look: Uint8Array): boolean {
    const key = lower(name);
    if (key !== 'pass') {
        return WORDS.includes(key) && !isKey(look);
    }
    return !opening(look, 0) && !isRandom(look, [0, run(look, isWord, 0)], SHORTEST_PASSWORD);
}

/** Whether `look` begins with what can be a key that encrypts another. */
function isKey(look: Uint8Array): boolean {
    const start = run(look, isKeyQuote, 0);
    return isRandom(look, [start, run(look, isKeyBody, start)], SHORTEST_KEY);
}

/**
 * Which of `keys` the name is that is there, and the name.
 *
 * An escape before a name is not part of it: in a literal `\npassword=` the `n` is none of its
 * letters, and neither is the `26` of `%26token=`.
 */
function keyAt(
    line: Uint8Array,
    [start, end]: Range,
    keys: readonly Entry[],
): readonly [number, string] | undefined {
    const from = Math.max(start, end - MOST_KEY_BYTES);
    const name = lossy(line.subarray(from, end));
    const before = lossy(line.subarray(Math.max(start - 1, 0), start));
    const escape = /(?:\\[nrt]|\\u.{4}|%..)/.exec(before + name)?.[0].slice(1) ?? '';
    return lookup(name.slice(escape.length), keys) ?? lookup(name, keys);
}

/**
 * How far from the margin a key is that starts at `start`, or nothing where more is before it than a
 * list's dashes, a mapping's `?` and `:` and a quote.
 */
function indentOf(line: Uint8Array, start: number): number | undefined {
    return back(line, isMargin, start) === 0 ? back(line, isQuote, start) : undefined;
}

/**
 * Where the value ends that comes right after `=`, up to what separates it from the next.
 *
 * In a query a quote and `;` separate the next as well. Elsewhere `key=` is a setting, whose value
 * may hold both but begins with no quote, which says that it is quoted. A quote ends it where one of
 * its kind is `behind` the key, and may begin a string the setting is written in. A `;` ends it
 * only where it ends the setting: before a space, the end of the line or the next `name=`, as a
 * connection string writes one. Where the key is `sure`, its value may be words, and a space ends it
 * only before the next `name=` or the end of the line.
 */
function joinedEnd(line: Uint8Array, from: number, { behind, sure }: Written): number {
    if (behind.query || isQuote(line[from])) {
        return queriedEnd(line, from);
    }
    const isSet = (byte: number | undefined) => isSetByte(byte) && !endsString(behind, byte);
    let end = run(line, isSet, from);
    for (;;) {
        // A path, and neither an escape nor a quote.
        if (isBackslash(line[end]) && end + 1 < line.length && !isEscape(line[end + 1])) {
            end = run(line, isSet, end + 2);
            continue;
        }
        if (has(line, ';', end) && !isEnd(line, end + 1)) {
            end = run(line, isSet, end + 1);
            continue;
        }
        const next = run(line, isSpace, end);
        if (!sure || next === end || next === line.length || startsSetting(line, next)) {
            return end;
        }
        end = run(line, isSet, next);
    }
}

/** Where the value ends that comes right after `=` in a query. */
function queriedEnd(line: Uint8Array, from: number): number {
    let end = run(line, isQueried, from);
    // A path, and neither an escape nor a quote.
    while (isBackslash(line[end]) && end + 1 < line.length && !isEscape(line[end + 1])) {
        end = run(line, isQueried, end + 2);
    }
    return end;
}

/** Whether a setting ends before `at`: the line does, or a space or the next setting follows. */
function isEnd(line: Uint8Array, at: number): boolean {
    return at === line.length || isSpace(line[at]) || startsSetting(line, at);
}

/**
 * The value after a key and an `=` that is written escaped, as a URL within a query writes it, and
 * as JSON within a string does. It is read as a value in a query is, and `%26`, an `&` written so,
 * ends it too.
 */
function escaped(
    line: Uint8Array,
    at: number,
    keys: readonly Entry[],
    references: readonly Entry[] | undefined,
): Found | undefined {
    const sign = ESCAPED_EQUALS.find(
        (equals) => lower(lossy(line.subarray(at, at + equals.length))) === equals,
    );
    if (sign === undefined) {
        return undefined;
    }
    const start = back(line, isName, at);
    const [key, name] = keyAt(line, [start, at], keys) ?? [];
    if (key === undefined || name === undefined) {
        return undefined;
    }
    const from = at + sign.length;
    let end = run(line, isEscapedValue, from);
    while (
        has(line, '%', end) &&
        lower(lossy(line.subarray(end, end + ESCAPED_AMPERSAND.length))) !== ESCAPED_AMPERSAND
    ) {
        end = run(line, isEscapedValue, end + 1);
    }
    const value: Range = [from, end];
    const text = line.subarray(from, end);
    const isNoValue =
        !isReal(line, value) ||
        isNamed(references, name, text) ||
        (!isSetting(keys, name) && isShort(value) && meansOtherwise(name, lossy(text)));
    return isNoValue ? undefined : { key, value };
}

/** The pairs of a cookie header. */
function pairs(line: Uint8Array, from: number): Range | undefined {
    let last = pair(line, from);
    let end = last;
    while (last !== undefined) {
        end = last;
        last = has(line, ';', end) ? pair(line, run(line, isSpace, end + 1)) : undefined;
    }
    return end === undefined ? undefined : [from, end];
}

/** Where the pair ends that starts at `from`. */
function pair(line: Uint8Array, from: number): number | undefined {
    const name = run(line, isPairName, from, Math.min(from + MOST_LOOK, line.length));
    // The `=` is a byte of a value too, so the value is read from it.
    return name > from && has(line, '=', name) ? run(line, isPairValue, name) : undefined;
}

const COMMA = 0x2c;

/** Where the parameters end that start at `from`: `username="…", uri=…`. */
function parameters(line: Uint8Array, from: number): number | undefined {
    let last = parameter(line, from);
    let end = last;
    while (last !== undefined) {
        end = last;
        const gap = run(line, isSeparator, end);
        last = line.subarray(end, gap).includes(COMMA) ? parameter(line, gap) : undefined;
    }
    return end;
}

/** Where the parameter ends that starts at `from`. */
function parameter(line: Uint8Array, from: number): number | undefined {
    const name = run(line, isParameterName, from);
    if (name === from || !has(line, '=', name)) {
        return undefined;
    }
    const value = name + 1;
    const escapes = run(line, isBackslash, value);
    if (has(line, '"', escapes)) {
        return Math.min(run(line, isUnquoted, escapes + 1) + 1, line.length);
    }
    const end = run(line, isParameterValue, value);
    return end > value ? end : undefined;
}

/** Whether `name` is spelled as a field and not as a word: joined, or with a capital within it. */
function isField(name: string): boolean {
    return /[_-]|[a-z][A-Z]/.test(name);
}

/**
 * Whether what is after `name` and a colon is its value, also where more words follow.
 * `first_pass: ` may begin a sentence, and `DB_PASS: ` does not.
 */
function isSure(name: string): boolean {
    return isAccount(name) || (isField(name) && !lower(name).endsWith('pass'));
}

function isAuthorization(name: string): boolean {
    return lower(name).endsWith('authorization');
}
