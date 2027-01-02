// What may stand between a key and its value, or in place of it: a tag and an anchor, and what begins
// a here-document or a here-string.
//
// Where two readers of a text would not agree, as a shell, PHP and YAML do not on `<<<word`, the
// reading that withholds more is taken.

import { lossy } from '@nightworksio/lunarlight-shared';

import { anyOf, has, members, noneOf } from './bytes.ts';
import { Pattern } from './pattern.ts';
import { type Quote, type Range, back, closing, opening, run } from './scan.ts';
import { MOST_KEY_BYTES, isReal, isSpace } from './values.ts';

/**
 * A tag that every YAML has, or that a program names by its address, and the one that says nothing:
 * none of them is a password that begins with its sign.
 */
export const KNOWN_TAG: string = String.raw`^!(?:!(?:str|binary|int|float|bool|null|seq|map|set|omap|pairs|timestamp|merge|value|yaml)|<(?:tag:|!)[^ \t>]*>)?$`;

const knownTag = new Pattern(KNOWN_TAG);
const isProperty = noneOf(' \t');
/** What ends a word of YAML between brackets, and a statement: no tag and no anchor ends in one. */
const isFlowMark = anyOf(',;)]}');
const isKeySign = anyOf(':=');

/**
 * The words that a here-document is ended with by custom, each alone or several joined by `_`, in
 * either case. Any other may be a secret: `password=<<<hunter2` hands one over.
 */
export const DELIMITERS: readonly string[] = [
    'doc',
    'eod',
    'eof',
    'eol',
    'eom',
    'eos',
    'eot',
    'end',
    'here',
    'heredoc',
    'nowdoc',
    'text',
    'txt',
    'sql',
    'json',
    'yaml',
    'yml',
    'xml',
    'html',
    'toml',
    'ini',
    'env',
    'pem',
    'cert',
    'key',
    'file',
    'data',
    'body',
    'content',
    'config',
    'input',
    'string',
    'message',
    'script',
];

const isHere = anyOf('<');
const isIndented = anyOf('-~');
const isBare = noneOf(' \t"\';|&)<>,');
/** As `isBare`, where a shell is given the word and no lines: all there is to the next blank. */
const isGivenBare = noneOf(' \t"\'');
const isNothing = anyOf('');
const isTab = anyOf('\t');
const isLetter = members((byte) => /[A-Za-z]/.test(String.fromCodePoint(byte)));
const isOfWord = members((byte) => /\w/.test(String.fromCodePoint(byte)));

/**
 * The tag and the anchor at `from`, in either order, where something follows them, or nothing does
 * and it is a tag that is known: each word that may be a password that begins with their sign,
 * without it, and where what they stand before starts. The line `ends` where `line` does, or a
 * marker follows. Before the header of a block, each is one whatever it ends with.
 *
 * One that ends in the sign of a key may be either. It is the key where `isKeyed` says of its end that
 * the rules know it, and the `stop` is there.
 */
export function propertiesAt(
    line: Uint8Array,
    from: number,
    { ends, isBlock = false }: { readonly ends: boolean; readonly isBlock?: boolean },
    isKeyed: (end: number) => boolean,
): { readonly words: readonly Range[]; readonly at: number; readonly stop?: number } {
    const words: Range[] = [];
    let at = from;
    for (const sign of has(line, '&', from) ? '&!' : '!&') {
        if (!has(line, sign, at)) {
            break;
        }
        const end = run(line, isProperty, at);
        const after = run(line, isSpace, end);
        const isKnown = knownTag.test(line.subarray(at, end));
        // Where the line does not end with it, a marker follows, which the word may go on with.
        const isLast = after === line.length ? ends : has(line, '#', after);
        if (!isKnown && (isLast || (!isBlock && isFlowMark(line[end - 1])))) {
            break;
        }
        if (!isBlock && isKeySign(line[end - 1]) && isKeyed(end)) {
            return { words, at, stop: end };
        }
        if (!isKnown) {
            words.push([at + 1, end]);
        }
        at = after;
    }
    return { words, at };
}

/** How a line that ends a here-document writes its word. */
export type Ending =
    /** With nothing before it, or a blank or a tab where its opener says so, and nothing after it. */
    | 'exact'
    | 'tabs'
    | 'blanks'
    /** With blanks before it, and after it what goes on its statement, as PHP alone takes it. */
    | 'php';

/** What begins at `<<` or `<<<`, in place of a value. */
export interface Here {
    /** Where its word is, or what stands for one. */
    readonly word: Range;
    /** Where its word starts, with its quote. */
    readonly from: number;
    /** Where what is after it starts, its closing quote passed. */
    readonly after: number;
    /**
     * How the lines after it end, where there are any of it, and whether its word is one by custom.
     * Another may be a secret, and is gone once it is withheld: then nothing says where they end.
     */
    readonly ends?: Ending | undefined;
    readonly isUsual: boolean;
    /** Whether its word is written between quotes, so that what is left of it can be told. */
    readonly inQuotes?: boolean | undefined;
    /** The quote its word is between, where the line does not close it. */
    readonly open?: Quote | undefined;
    /** What is before it in the command it is handed to, where that is more than a name. */
    readonly command?: Range | undefined;
}

/** What is said of the value that a here-document may stand in place of. */
export interface Site {
    /**
     * What it stands after: a flag, whose argument no PHP is, or a blank between a key and it, as a
     * shell has none after a name. Nothing where it is right after its key.
     */
    readonly after?: 'flag' | 'blank' | undefined;
    /** Whether the line ends where its bytes do, and no marker follows. */
    readonly ends: boolean;
    /** Whether what is read starts within a command that is given one, as a line before began it. */
    readonly isWithin?: boolean;
    /** Where the last `<<` of the line is, or `<<<` where it has none, as `lastHere` has it. */
    readonly last: number;
    /** Whether its word ends where a shell has it end, and `<<<` is given one. */
    readonly isShort?: boolean | undefined;
}

/** What of `here` in `line` is withheld: its command, where it has more than a name, and its word. */
export function withheldOf(line: Uint8Array, { word, ends, isUsual, command }: Here): Range[] {
    const isLeft = word[0] === word[1] || (ends === undefined ? !isReal(line, word) : isUsual);
    return [...(command && isReal(line, command) ? [command] : []), ...(isLeft ? [] : [word])];
}

/** Where the last `<<` of `line` starts, the last `<<<` where there is none, or -1. */
export function lastHere(line: Uint8Array): number {
    let string = -1;
    for (let end = line.lastIndexOf(0x3c) + 1; end > 0;) {
        const start = back(line, isHere, end);
        if (end - start === 2) {
            return start;
        }
        if (end - start === 3) {
            string = Math.max(string, start);
        }
        end = line.subarray(0, start).lastIndexOf(0x3c) + 1;
    }
    return string;
}

/** Where the command starts whose output is given at `from`, in quotes or not, where one is. */
export function commandAt(line: Uint8Array, from: number): number | undefined {
    const at = from + Number(has(line, '"$(', from));
    return has(line, '$(', at) ? at + 2 : undefined;
}

/**
 * The here-document or the here-string that is given at `from`, at once or to a command:
 * `<<EOT`, `<<-EOT`, `<<~EOT`, `<<<word`, `$(cat <<EOT`.
 *
 * A shell reads `<<<word` as the word, and PHP as the start of lines. After a flag no PHP is, and
 * after a name with no blank it is only where the word is one by custom and ends its line. The word
 * is withheld but where lines follow and it is one by custom.
 */
export function hereIn(line: Uint8Array, from: number, site: Site): Here | undefined {
    const isQuoted = has(line, '"$(', from);
    const command = commandAt(line, from) ?? from;
    // Where a marker follows, it is what the rest of this stands in: the sign before it is left.
    const isCut = (at: number) => at === line.length && !site.ends;
    const isCommand = site.isWithin === true || command > from;
    if (isCommand && isCut(command)) {
        return { word: [command, command], from: command, after: command, isUsual: false };
    }
    const isGiven = isCommand && site.last >= command;
    const at = isGiven ? site.last : from;
    const signs = run(line, isHere, at);
    const isString = signs - at === 3;
    // A here-string between quotes is a part of what is between them.
    if (signs - at !== 2 && (!isString || (isQuoted && isGiven))) {
        return undefined;
    }
    const sign = !isString && isIndented(line[signs]) ? line[signs] : undefined;
    const first = run(line, isSpace, signs + Number(sign !== undefined));
    // Its quotes are those of a string, so an escaped one within them ends nothing.
    const string = opening(line, first, { isShort: site.isShort });
    const quote = string?.quote;
    const start = string?.start ?? first + Number(has(line, '\\', first));
    const close = quote && closing(line, start, quote);
    const isOfWord = isString ? isGivenBare : isBare;
    const end = quote ? line.length : run(line, isOfWord, start);
    const [stop, after] = close ?? [end, end];
    // What is glued to an empty string may be what is given.
    if (stop === start && !isCut(stop) && !(isString && quote)) {
        return undefined;
    }
    const word: Range = [start, stop];
    const isWhole = quote === undefined ? stop < line.length || site.ends : close !== undefined;
    const isUsual = isWhole && isDelimiter(line.subarray(start, stop));
    const before = back(line, isSpace, at, command);
    const isNamed = run(line, isLetter, run(line, isSpace, command)) >= before;
    const inCommand = {
        word,
        from: first,
        after,
        isUsual,
        inQuotes: quote !== undefined,
        open: close ? undefined : quote,
        command: isNamed ? undefined : ([command, before] as const),
    };
    if (isString) {
        const isAlone = site.ends && run(line, isSpace, after) === line.length;
        const isPhp = !isGiven && site.after !== 'flag' && !site.isShort;
        if (isPhp && (site.after === 'blank' || (isUsual && isAlone))) {
            return { ...inCommand, isUsual: isUsual && isAlone, ends: 'php', command: undefined };
        }
        return { ...inCommand, isUsual: false };
    }
    const isIndentedFar = sign === 0x7e || (!isGiven && site.after === 'blank');
    const indented = isIndentedFar ? 'blanks' : 'tabs';
    const ends = sign === undefined ? 'exact' : indented;
    return { ...inCommand, ends };
}

/** Whether `word` ends a here-document by custom. */
function isDelimiter(word: Uint8Array): boolean {
    // None is as long as a name may be.
    return (
        word.length <= MOST_KEY_BYTES &&
        lossy(word)
            .toLowerCase()
            .split('_')
            .every((part) => DELIMITERS.includes(part))
    );
}

/**
 * Where in `line` the `word` is past that ends a here-document as `ends` says, or nothing where the
 * line does not.
 */
export function hereEnd(line: Uint8Array, word: Uint8Array, ends: Ending): number | undefined {
    const indent = { exact: isNothing, tabs: isTab, blanks: isSpace, php: isSpace }[ends];
    const start = run(line, indent, 0);
    const end = start + word.length;
    const isWord = word.every((byte, index) => line[start + index] === byte);
    const isLast = ends === 'php' ? !isOfWord(line[end]) : end === line.length;
    return isWord && isLast ? end : undefined;
}
