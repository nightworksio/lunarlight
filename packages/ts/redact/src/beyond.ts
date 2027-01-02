// The values that go on past the line they start on, and how far each goes:
//
// - the lines below a key that are further from the margin than it: a block, `password: |`; a plain
//   value that goes on, as YAML and a folded header write one; and one that starts below its key;
// - a string that no quote closes on its line, to the quote that does;
// - a here-document, `password = <<EOT`, to the line that begins with its word;
// - a line that ends in a backslash, as a .properties file goes on, to the next that does not.
//
// Nothing else ends one, and no count of lines or bytes does: the rest of the secret would be shown.
// The price is that what never ends hides everything after it, as one stray `password: "` does up to
// the next quote of its kind. So a string is only open where it starts the value of a key.
//
// Languages do not agree where some of these end: a backslash before a `'` escapes it or not, `<<<` is
// given a word or lines, a line that ends in a backslash goes on or is a path, and plain text goes on
// over a line that reads as another key. So each line is read both ways, each with what it leaves to
// the next, and what either of them withholds goes: to hide more must not hide where another
// credential starts.
//
// What is glued to a value goes with it, `"abc"def` and `[REDACTED]def`: to the next blank, and to a
// comma, a semicolon, a closing bracket and what ends a word in a query, a tag or a command.
//
// It is told last, of a text whose other matches are known, and read as it is written without them:
// what the rules took and the markers that were there are one sign that is no quote, no blank and no
// end of a line. So a text redacted again reads as it was read.

import { append } from '@nightworksio/lunarlight-shared';

import { anyOf, has, members, noneOf } from './bytes.ts';
import { isBreak, lines } from './breaks.ts';
import { type Opener, isHeader, siteOf } from './fields.ts';
import {
    type Ending,
    type Here,
    type Site,
    commandAt,
    hereEnd,
    hereIn,
    lastHere,
    propertiesAt,
} from './opener.ts';
import { Pattern } from './pattern.ts';
import type { Carried } from './rules.ts';
import {
    type Quote,
    type Range,
    back,
    closing,
    firstOf,
    isApart,
    opening,
    plainWord,
    quoting,
    run,
    wordEnd,
} from './scan.ts';
import { isReal, isSpace, isWord } from './values.ts';

/**
 * The line below a key with nothing after it that is no value: an entry of a mapping, which has a key
 * of its own. What is in a list there, or between brackets, is the key's.
 */
export const ENTRY: string = String.raw`^(?:\?[ \t]|["']?[A-Za-z0-9_./$-]+["']?[ \t]*:(?:[ \t]|$))`;

const entry = new Pattern(ENTRY);
const isBackslash = anyOf('\\');
const isApostrophe = anyOf("'");
/** What a tag and an anchor each begin with. */
const isProperty = anyOf('!&');
const isGiven = noneOf(' \t');
const isDash = anyOf('-');
const isOpener = anyOf('[{');
const isBacktick = anyOf('`');
/** What a run of backticks is of, each with backslashes before it or not. */
const isOfTicks = anyOf('`\\');
const isKeySign = anyOf(':=');
const isNoKeySign = noneOf(':=');
const isOfName = members((byte) => /[A-Za-z0-9_-]/.test(String.fromCodePoint(byte)));
const isQuote = anyOf('"\'');
/** What a sentence ends with, the string that all of it is in, or an empty tag. */
const isLast = anyOf('"\'`.:!?/\\');
/** What a backslash before it says something else of: it ends a word too. */
const isEscape = anyOf('"\'nrt\\');
/** What stands in a line for each byte that is gone from it. */
const GONE = 0;
const isPad = anyOf('=');
const isOfBase64 = members((byte) => /[A-Za-z0-9+/]/.test(String.fromCodePoint(byte)));
/** What joins the words of a name, as in `api_key`, and what begins the word of a here-document. */
const isJoint = anyOf('_-<');
const isGoneByte = members((byte) => byte === GONE);
const isLeft = members((byte) => byte !== GONE && isGiven(byte));
const isOfItem = members((byte) => isLeft(byte) && byte !== 0x2c);

/** What a value goes on to. */
type Until =
    | {
          readonly is: 'quote';
          readonly key: number;
          readonly quote: Quote;
          /** Whether the string is glued to a value, so that its quotes go with it. */
          readonly isGlued?: true;
      }
    | {
          readonly is: 'word';
          readonly key: number;
          readonly word: Uint8Array;
          readonly ends: Ending;
      }
    /** Nothing, as what would end it is withheld itself. */
    | { readonly is: 'never'; readonly key: number }
    /**
     * Nothing either, where the quote that the word of a here-document is between is open, and may
     * close where what is gone ends.
     */
    | { readonly is: 'opened'; readonly key: number; readonly quote: Quote }
    | { readonly is: 'line'; readonly key: number }
    /** What a command is given, where the line that began it goes on. */
    | { readonly is: 'command'; readonly key: number }
    /** A line, where the one it stands on ends in a backslash with no blank before it. */
    | {
          readonly is: 'glued';
          readonly key: number;
          /** Whether what the line goes on with is glued to the value too. */
          readonly isRest?: boolean;
          /** Whether it is the word after a flag, which goes on to the next blank or quote. */
          readonly isArgument?: boolean;
          /** Whether what it ends in may be a key, which a plain value after a colon is not read for. */
          readonly mayHoldKey?: boolean | undefined;
      }
    /** What is glued to a value, where the line goes on after what is gone. */
    | { readonly is: 'rest'; readonly key: number };

/** A value that is the lines further from the margin than its key. */
interface Below {
    readonly key: number;
    readonly indent: number;
    /**
     * Whether some of it is known to be there. Where it is not, the first line says whether it is a
     * value.
     */
    readonly begun: boolean;
    /** Whether the header of a block is before it, so that a line that reads as a key is of it. */
    readonly isBlock?: boolean | undefined;
    /** Whether it is a list as far from the margin as its key, as YAML lets one be. */
    readonly listed?: boolean | undefined;
    /**
     * Whether it is one only where nothing stands after it on its line, as after an `=`, and the line
     * goes on after what is gone.
     */
    readonly alone?: boolean | undefined;
}

/** The values that go on past a line, which is all that is remembered of them. */
export interface Beyond {
    /** The value that is the lines below its key. */
    readonly lines?: Below | undefined;
    /** What ends the value that is open, whatever the margin says. */
    readonly until?: Until | undefined;
    /**
     * Where the line that opened one goes on after what is gone: whether what is left of it may open
     * another. None of it is of the value.
     */
    readonly tail?: 'open' | 'shut' | undefined;
    /** Whether an apostrophe is open where the line goes on after what is gone. */
    readonly apostrophe?: true | undefined;
    /** The key of what is hidden to the end of each line, as more than one reading of it is left. */
    readonly hidden?: number | undefined;
    /** The quote that is open as a shell reads the line, where that is hidden or goes on. */
    readonly quoting?: number | undefined;
}

/** Whether the next line may be of a value, by either reading. */
function isOpen({ beyond, shorter }: Carried): boolean {
    return [beyond, shorter].some(
        (one) => (one?.lines ?? one?.until ?? one?.hidden ?? one?.quoting) !== undefined,
    );
}

/** A part of a value that goes on, and which key that is. */
export interface Part {
    readonly key: number;
    readonly value: Range;
}

/** A line as it is written without what is gone from it. */
interface Line {
    readonly start: number;
    /** Its bytes, and one more that is gone where its end is. */
    readonly view: Uint8Array;
    /** As `view`, with what the rules took of it, and without the markers that were there. */
    readonly raw: Uint8Array;
    /** Whether the end of the line before it is gone, so that it is written on that one. */
    readonly joined: boolean;
    /** Whether it ends where its view does, and not where what is gone does. */
    readonly ends: boolean;
    /** Where its last word starts. */
    readonly word: number;
    /** Where the last `<<` in it starts, as `lastHere` has it. */
    readonly last: number;
    /** Where the backslashes start that it ends with. An odd number of them says it goes on. */
    readonly slashes: number;
    /** Whether it is read the shorter way, where languages do not agree. */
    readonly isShort: boolean;
    /** What was told last of it, so that a word with many keys in it is read once. */
    readonly told: Told;
}

/** What is told of a part of a line, and of whatever starts within it. */
interface Verdict {
    from: number;
    stop: number;
    is: boolean;
}

/** What was told last of a line. */
interface Told {
    /** Whether the word up to the next blank ends as a key does before its value. */
    readonly key: Verdict;
    /** Whether that word is what names the value after it. */
    readonly name: Verdict;
    /** Whether what is up to the next byte that is odd in a word is a plain one. */
    readonly plain: Verdict;
}

const untold = (): Verdict => ({ from: 0, stop: 0, is: false });

/** What `verdict` says of `from`, and where it says nothing, what `tell` does of it up to a place. */
function asked(
    verdict: Verdict,
    from: number,
    tell: () => { readonly stop: number; readonly is: boolean },
): boolean {
    if (from < verdict.from || from >= verdict.stop) {
        Object.assign(verdict, tell(), { from });
    }
    return verdict.is;
}

/**
 * Whether the word of `line` that `from` is in is what names the value after it: it ends as a key does,
 * the sign of one follows it, or it opens a list or an object.
 */
function isNameAt({ raw, told }: Line, from: number): boolean {
    return asked(told.name, from, () => {
        const stop = run(raw, isGiven, from);
        const isNamed = isOpener(raw[stop - 1]) || isKeySign(raw[run(raw, isSpace, stop)]);
        return { stop, is: isNamed || endsInKey(raw, from, stop) };
    });
}

/** Whether the word of `line` that `from` is in ends as a key does before its value. */
function isKeyAt({ raw, told }: Line, from: number): boolean {
    return asked(told.key, from, () => {
        const stop = run(raw, isGiven, from);
        return { stop, is: endsInKey(raw, from, stop) };
    });
}

/**
 * Whether the word of `line` at `from` is a plain one. Whatever starts within it ends at the same byte,
 * so one answer is for all of them; what begins with a sign is read for itself.
 */
function isPlainAt({ raw, told }: Line, from: number): boolean {
    return asked(told.plain, from, () => ({
        stop: wordEnd(raw, from),
        is: plainWord(raw, from) !== undefined,
    }));
}

/**
 * The parts of `text` that are of a value that goes on past its line, in their order, where `taken` is
 * what the rules took of it and `openers` the keys whose value may, in order.
 *
 * A marker of `walls`, which are in order and apart, is left as it is, and ends nothing. What is
 * before it and after it goes, each as a marker of its own. A blank line, and one that `isUnread`,
 * ends nothing either.
 */
export function beyond(
    text: Uint8Array,
    taken: readonly Range[],
    walls: readonly Range[],
    isUnread: (at: number) => boolean,
    openers: readonly Opener[],
    carried: Carried,
): Part[] {
    if (text.length === 0) {
        return [];
    }
    const between = (text: Uint8Array, [start, end]: Range, key: number): Part[] => {
        const found: Part[] = [];
        let from = start;
        const first = firstOf(walls, ([, last]) => last > start);
        // Each in turn, and not the rest of them at once: a text may have one in every line.
        for (let at = first, next = walls[at]; next && next[1] <= end; next = walls[++at]) {
            append(found, unblank(text, [from, next[0]], key));
            from = next[1];
        }
        append(found, unblank(text, [from, end], key));
        return found;
    };
    const gone = merged([[0, carried.covered ?? 0], ...taken, ...walls]);
    const parts: Part[] = [];
    let opener = 0;
    let region = 0;
    let isNextJoined = carried.joined === true;
    let joined = isNextJoined;
    for (const [start, end] of lines(text, 0, text.length)) {
        joined = isNextJoined;
        const taken: Range[] = [];
        for (let next = gone[region]; next && next[0] <= end; next = gone[region]) {
            taken.push(next);
            // It goes on in the next line, which looks at it again.
            if (next[1] > end) {
                break;
            }
            region++;
        }
        const isEndGone = end < text.length && (taken.at(-1)?.[1] ?? 0) > end;
        const ends = end < text.length && !isEndGone;
        isNextJoined = isEndGone;
        const inLine: Opener[] = [];
        for (let next = openers[opener]; next && next.at <= end; next = openers[++opener]) {
            inLine.push(next);
        }
        // Most lines open nothing and are of nothing.
        if (ends && inLine.length === 0 && !isOpen(carried)) {
            carried.beyond = undefined;
            carried.shorter = undefined;
            continue;
        }
        const view = text.slice(start, isEndGone ? end + 1 : end);
        const raw = view.slice();
        for (const [from, to] of taken) {
            view.fill(GONE, Math.max(from - start, 0), to - start);
        }
        const wall = firstOf(walls, ([, last]) => last > start);
        for (let at = wall, next = walls[at]; next && next[0] <= end; next = walls[++at]) {
            raw.fill(GONE, Math.max(next[0] - start, 0), next[1] - start);
        }
        // Where its last word and its last backslashes start are looked for once, and not for each
        // key of the line.
        const word = back(view, isGiven, view.length);
        const slashes = back(view, isBackslash, view.length);
        const last = lastHere(view);
        const told: Told = { key: untold(), name: untold(), plain: untold() };
        const place = { start, joined, ends, word, last, slashes };
        const line: Line = { ...place, view, raw, isShort: false, told };
        if (isUnread(start)) {
            carried.beyond = unread(line, carried.beyond);
            carried.shorter = unread(line, carried.shorter);
            continue;
        }
        const longer = reads(line, inLine, carried.beyond);
        const shorter = reads({ ...line, isShort: true }, inLine, carried.shorter);
        carried.beyond = longer.beyond;
        carried.shorter = shorter.beyond;
        for (const { key, value } of [...longer.parts, ...shorter.parts]) {
            append(parts, between(text, [start + value[0], Math.min(start + value[1], end)], key));
        }
    }
    carried.within = !isBreak(text.at(-1));
    carried.joined = joined || carried.within;
    return parts;
}

/** What goes on past `line`, which is not read, of the values that were open `before` it. */
function unread(line: Line, before: Beyond = {}): Beyond {
    // What is left of the line that opened a value ends with this one, and nothing stands on it: a
    // line that is not read goes whole.
    const lines = settled(before.lines, { ...line, word: 0 });
    const { until, tail } = before;
    const isOfLine = ['glued', 'rest', 'command'].includes(until?.is ?? '');
    return line.ends
        ? { ...before, lines, tail: undefined, until: isOfLine ? undefined : until }
        : { ...before, lines, tail };
}

/**
 * The value `below` once `line` is read, which goes on the one that opened it where that is `joined`:
 * none, where it is one only where nothing stands after it.
 */
function settled(below: Below | undefined, { word, joined, ends }: Line): Below | undefined {
    if (below?.alone !== true) {
        return below;
    }
    const alone = joined && !ends ? true : undefined;
    return joined && word > 0 ? undefined : { ...below, alone };
}

/**
 * What of `line` is of a value that goes on past one, where `open` is what went on past the line
 * before it, and what goes on past this one.
 */
function reads(
    line: Line,
    openers: readonly Opener[],
    open: Beyond | undefined,
): { readonly parts: readonly Part[]; readonly beyond: Beyond | undefined } {
    const { start, view, joined, ends, isShort } = line;
    const before = joined ? open : { ...open, tail: undefined };
    const { until, tail } = before ?? {};
    const lines = settled(before?.lines, line);
    const parts: Part[] = [];
    let hidden = before?.hidden;
    let hiddenFrom = 0;
    const hide = (from: number | undefined, key: number) => {
        if (from !== undefined && hidden === undefined) {
            hidden = key;
            hiddenFrom = from;
        }
    };
    let apostrophe = joined && before?.apostrophe === true;
    let beyond: Beyond = { lines, until, tail };
    let from = 0;
    if (tail === 'shut') {
        from = view.length + 1;
        if (until?.is === 'opened') {
            // The rest of the word goes, and what is after it on its line is left.
            const { key, quote } = until;
            const close = closing(view, 0, quote);
            parts.push({ key, value: [0, close?.[0] ?? view.length] });
            beyond = { lines, tail, until: close ? { is: 'never', key } : until };
        }
    } else if (until?.is === 'glued') {
        // This, a `rest` and a `command` are what a line goes on to, and never the next one's.
        const { key } = until;
        const rest = until.isRest === true ? glue(line, 0, key) : undefined;
        hide(rest && until.mayHoldKey && isKeyAt(line, 0) ? 0 : rest?.hidden, key);
        const word = until.isArgument === true ? run(view, isWord, 0) : 0;
        const isArgument = until.isArgument === true && word === view.length;
        const glued = gluedOn(line, key, 0, { isArgument, mayHoldKey: until.mayHoldKey });
        beyond = { ...beyond, until: either(rest, glued) };
        append(parts, rest?.values.map((value) => ({ key, value })) ?? []);
        parts.push({ key, value: [0, word] });
    } else if (until?.is === 'rest') {
        const { key } = until;
        const rest = glue(line, 0, key);
        hide(rest.hidden, key);
        beyond = { ...beyond, until: rest.until };
        append(
            parts,
            rest.values.map((value) => ({ key, value })),
        );
    } else if (until?.is === 'command') {
        const given = givenTo(line, 0, until.key, true);
        beyond = { ...beyond, until: undefined, ...given?.beyond };
        from = given?.from ?? 0;
        const { key } = until;
        hide(given?.hidden, key);
        append(parts, given?.values.map((value) => ({ key, value })) ?? []);
    } else if (until) {
        const { key } = until;
        const { to, from: after } = endOf(line, until);
        const isGlued = until.is === 'quote' && until.isGlued === true;
        // What is in a string that is glued to a value is read for keys, as it is where the line closes
        // it.
        if (after === undefined) {
            from = view.length + 1;
        } else {
            from = isGlued ? 0 : after;
        }
        const rest =
            after !== undefined && until.is === 'quote' ? glue(line, after, key) : undefined;
        hide(isGlued && rest?.hidden !== undefined ? 0 : rest?.hidden, key);
        beyond = after === undefined ? beyond : { lines, tail, until: rest?.until };
        append(
            parts,
            rest && isGlued
                ? rest.values.map(([, end]) => ({ key, value: [0, back(view, isLast, end)] }))
                : [[0, to] as const, ...(rest?.values ?? [])].map((value) => ({ key, value })),
        );
    } else if (lines && tail === undefined) {
        const first = run(view, isSpace, 0);
        const isEntry = (at: number) => entry.test(view.subarray(run(view, isSpace, at)));
        const isSure = lines.isBlock === true || (lines.begun && !isShort);
        const isOne = isSure || !isEntry(first);
        const dash = run(view, isDash, first, first + 1);
        const isItem =
            !joined &&
            (lines.listed ?? !lines.begun) &&
            first === lines.indent &&
            dash > first &&
            !isGiven(view[dash]) &&
            !(isShort && isEntry(dash));
        if (joined || first === view.length || (first > lines.indent && isOne) || isItem) {
            const begun = lines.begun || joined || first < view.length;
            beyond = { lines: { ...lines, begun, listed: lines.listed ?? (isItem || undefined) } };
            // The dash is left, for whoever reads the text again to know the list by.
            parts.push({ key: lines.key, value: [isItem ? dash : 0, view.length] });
            from = view.length + 1;
        } else {
            beyond = {};
        }
    }
    let counted = 0;
    let glued = 0;
    let since = 0;
    const count = (to: number) => {
        for (const byte of view.subarray(counted, to)) {
            apostrophe = apostrophe !== isApostrophe(byte);
        }
        counted = to;
    };
    for (const opener of openers) {
        const at = opener.at - start;
        // What is written within a string is none of its line.
        if (at >= since && at < from) {
            continue;
        }
        count(at);
        const opened = opens(line, at, opener, apostrophe, glued);
        glued = opened.glued ?? glued;
        hide(opened.hidden, opener.key);
        beyond = { ...beyond, ...opened.beyond };
        from = opened.from;
        since = opened.since ?? 0;
        append(
            parts,
            opened.values.map((value) => ({ key: opener.key, value })),
        );
    }
    count(view.length);
    // What a shell has open is told from the start of the line, or of those that are hidden.
    const quote = quoting(line.raw, before?.quoting, isShort);
    if (hidden !== undefined) {
        parts.push({ key: hidden, value: [hiddenFrom, view.length] });
    }
    const slashes = view.length - back(line.raw, isBackslash, view.length);
    const isOn = hidden !== undefined && (!ends || slashes % 2 === 1 || quote !== undefined);
    const shell = { hidden: isOn ? hidden : undefined, quoting: isOn || !ends ? quote : undefined };
    const left = ends
        ? { ...beyond, ...shell, tail: undefined }
        : { ...beyond, ...shell, apostrophe: apostrophe || undefined };
    const isLeft = Object.values(left).some((one) => one !== undefined);
    return { parts, beyond: isLeft ? left : undefined };
}

/**
 * How much of the start of `view` is of the value that goes on `until` something, and where what is
 * after that starts, where it is in the line.
 */
function endOf(
    line: Line,
    until: Exclude<Until, { readonly is: 'glued' | 'rest' | 'command' }>,
): { readonly to: number; readonly from?: number | undefined } {
    const { view, joined, ends, slashes } = line;
    switch (until.is) {
        case 'quote': {
            const [to, from] = closing(view, 0, until.quote) ?? [view.length];
            return { to, from };
        }
        case 'word': {
            const from = joined ? undefined : hereEnd(view, until.word, until.ends);
            return { to: from === undefined ? view.length : 0, from };
        }
        case 'never':
        case 'opened':
            return { to: view.length };
        case 'line': {
            // The sign that says it goes on is left, for whoever reads the text again. A blank line is
            // passed, as the one between the two of a `\r\n` is.
            const isBlank = !joined && run(view, isSpace, 0) === view.length;
            const isLast = ends && !isBlank && !goesOn(line);
            return isLast ? { to: view.length, from: view.length } : { to: slashes };
        }
    }
}

/**
 * What goes on past `line` of a value with no blank in it, which is the line `from` there on, and
 * what is known of `it`.
 */
function gluedOn(
    line: Line,
    key: number,
    from: number,
    it: { readonly isArgument?: boolean; readonly mayHoldKey?: boolean | undefined },
): Until | undefined {
    if (line.word > from || (line.ends && (line.isShort || !goesOn(line)))) {
        return undefined;
    }
    return line.ends ? { is: 'line', key } : { is: 'glued', key, ...it };
}

/** Whether a line ends in a backslash that none escapes. */
function goesOn({ view, slashes }: Line): boolean {
    return (view.length - slashes) % 2 === 1;
}

/** What goes on past a line of the value that an opener starts. */
interface Opened {
    readonly beyond?: Beyond | undefined;
    /** Where what follows it starts, past the string it is, where it is one that closes. */
    readonly from: number;
    /** Where that is, past the tag and the anchor, which may have a key in them. */
    readonly since?: number | undefined;
    /**
     * What is in the string, where the line does not close it or not all of it is left, and what is
     * glued to a value.
     */
    readonly values: readonly Range[];
    /** How far the line was read for what is glued to it. */
    readonly glued?: number | undefined;
    /** Where what is hidden to the end of the line starts, where it can be read more ways than one. */
    readonly hidden?: number | undefined;
}

/**
 * What goes on past `line` of the here-document or the here-string that a value is given at `from`,
 * or a command that is given one and that `isWithin` the line already, where one is.
 */
function givenTo(
    line: Line,
    from: number,
    key: number,
    isWithin: boolean,
    site: Site = siteOf('joined', line.ends, line.last),
    glued = 0,
): Opened | undefined {
    const { view } = line;
    const end = view.length;
    const isCommand = isWithin || commandAt(line.raw, from) !== undefined;
    if (isCommand && line.last < from && !line.ends) {
        return { beyond: { until: { is: 'command', key } }, from, values: [] };
    }
    const here = hereIn(view, from, { ...site, isWithin: isCommand, isShort: line.isShort });
    if (!here) {
        return undefined;
    }
    const { word, after, ends, isUsual, inQuotes, open } = here;
    const isCut = view.subarray(...word).includes(GONE);
    const isString = ends === undefined || ends === 'php';
    // What withholds the word of lines that ends in a key takes that from the value after it.
    const isMore =
        (isString && !isPlainAt(line, here.from)) ||
        ((isString || !isUsual) && namesNext(line, here));
    const hidden = isMore ? here.from : undefined;
    if (ends === undefined && open !== undefined) {
        const until: Until = { is: 'quote', key, quote: open };
        return { beyond: { until }, from: end + 1, hidden, values: [word] };
    }
    // What is left of one between quotes that something is gone from goes too, as of a string.
    const values = inQuotes && isCut ? [word] : [];
    if (ends === undefined) {
        const start = inQuotes ? after : word[0];
        const rest = isCut && start >= glued ? glue(line, start, key) : undefined;
        return {
            beyond: goingOn(either(rest, gluedOn(line, key, word[0], {}))),
            from: past(rest, after, end),
            glued: rest?.end,
            hidden: hidden ?? rest?.hidden,
            values: [...values, ...(rest?.values ?? [])],
        };
    }
    const unusual: Until =
        open === undefined ? { is: 'never', key } : { is: 'opened', key, quote: open };
    const until: Until = isUsual ? { is: 'word', key, word: view.slice(...word), ends } : unusual;
    // What is glued to the word may be a value that looks like one, or a key with the next for its own.
    const last = isCommand ? after : run(view, isLeft, after);
    const isKey = last > after && isKeySign(line.raw[last - 1]);
    return {
        beyond: { until, tail: 'shut' },
        from: end + 1,
        hidden: hidden ?? (isKey ? after : undefined),
        values: last > after ? [...values, [after, last]] : values,
    };
}

/**
 * Whether the word of `here` is what names the value after it. No Base64 ends the lines of a here-document.
 */
function namesNext(line: Line, { from, word, ends }: Here): boolean {
    return isNameAt(line, from) || (ends !== undefined && isKeySign(line.raw[word[1] - 1]));
}

/** What is glued to a value, and what that goes on to past its line. */
interface Rest {
    readonly values: readonly Range[];
    /** How far the line was read for it. */
    readonly end: number;
    readonly until?: Until | undefined;
    /** Where it starts, where it can be read more ways than one. */
    readonly hidden?: number | undefined;
}

/** What a value goes on to that a `rest` is glued to, and that is `glued` to the next line or not. */
function either(rest: Rest | undefined, glued: Until | undefined): Until | undefined {
    if (rest?.until?.is === 'quote' || glued === undefined) {
        return rest?.until;
    }
    return glued.is === 'glued' ? { ...glued, isRest: rest?.until !== undefined } : glued;
}

/**
 * Where what follows a value starts that ends at `from`: nowhere before the `end` of the line where a
 * string that is glued to it goes on past that, as what is in the string is none of its line.
 */
function past(rest: Rest | undefined, from: number, end: number): number {
    return rest?.until?.is === 'quote' ? end + 1 : from;
}

/** Whether what ends at `end` is what Base64 writes and fills up with `=`, and no name of a key. */
function isPadded(text: Uint8Array, from: number, end: number): boolean {
    const last = back(text, isPad, end, from);
    const first = back(text, isOfBase64, last, from);
    const isPart = first > from && isJoint(text[first - 1]);
    return end - last <= 2 && first < last && (end - first) % 4 === 0 && !isPart;
}

/** Whether what ends at `end` does as a key or a flag does before its value, which is the next word. */
function endsInKey(text: Uint8Array, from: number, end: number): boolean {
    const isKey = isKeySign(text[end - 1]) && !isPadded(text, from, end);
    return (
        end > from && (isKey || has(text.subarray(0, end), '--', back(text, isOfName, end, from)))
    );
}

/** Whether the sign of a key, or a flag after a blank, is in `text` between `from` and `end`. */
function namesMore(text: Uint8Array, from: number, end: number): boolean {
    if (run(text, isNoKeySign, from, end) < end) {
        return true;
    }
    for (let at = run(text, isGiven, from, end); at < end; at = run(text, isGiven, at + 1, end)) {
        if (at + 1 < end && isDash(text[at + 1])) {
            return true;
        }
    }
    return false;
}

/**
 * Whether what is gone from `from` on may have a key in it whose value is past it: where its first word
 * ends in one, or all of it does, or it is more than a word or behind an anchor.
 */
function holdsKey(line: Line, from: number, isTagged: boolean): boolean {
    const { view, raw } = line;
    const end = run(view, isGoneByte, from);
    const isLong = isTagged || plainWord(raw.subarray(0, end), from) !== end;
    const isMore = isLong && namesMore(raw, from, end);
    return isMore || isKeyAt(line, from) || endsInKey(raw, from, end);
}

/** What goes on `until` something, or nothing that stands over what went on before. */
function goingOn(until: Until | undefined): Beyond {
    return until ? { until } : {};
}

/**
 * What is glued to the value of `key` that ends at `from`: to the next blank, or to what ends a word,
 * and through each string that closes on the line. What a sentence or the string around it all ends
 * with is left. A string that something is gone from goes on past the line where it does not close,
 * as it may have closed in that. What may be more than a word of a shell is hidden.
 */
function glue({ view, ends, slashes }: Line, from: number, key: number): Rest {
    let end = from;
    let isClosed = true;
    while (end < view.length) {
        const string = isClosed ? opening(view, end) : undefined;
        // A quote before the end of a word is the last one of what all of this is in.
        if (string && !isApart(view[string.start])) {
            const closed = closing(view, string.start, string.quote);
            if (closed) {
                end = closed[1];
                continue;
            }
            if (view.subarray(string.start).includes(GONE)) {
                const { quote } = string;
                const until: Until = { is: 'quote', key, quote, isGlued: true };
                return { values: [[from, view.length]], end: view.length, until };
            }
            isClosed = false;
        }
        const isEnd = isApart(view[end]) || (isBackslash(view[end]) && isEscape(view[end + 1]));
        if (isEnd) {
            return { values: [[from, back(view, isLast, end, from)]], end };
        }
        // What a shell reads there is not told: a blank with a backslash before it, a command.
        const isEscaped = isBackslash(view[end]) && end < slashes;
        if (isEscaped || isBacktick(view[end]) || has(view, '$(', end) || has(view, '${', end)) {
            return { values: [], end: view.length, hidden: from };
        }
        end++;
    }
    const until: Until | undefined = ends ? undefined : { is: 'rest', key };
    return { values: [[from, back(view, isLast, end, from)]], end, until };
}

/**
 * What goes on past `line` of the value that `opener` starts at `at`. What is glued to one before it
 * is known up to `glued`, and not looked for again.
 */
function valueAt(
    line: Line,
    at: number,
    { key, form, indent, header, tagged, stop }: Opener,
    apostrophe: boolean,
    glued: number,
): Opened {
    const { view, slashes, isShort } = line;
    const end = view.length;
    const start = run(view, isSpace, at);
    const isYaml = form === 'yaml';
    const isBlock = header === true || (isYaml && isHeader(view.subarray(start), true));
    if (isBlock && indent !== undefined) {
        return {
            beyond: {
                lines: { key, indent, begun: true, isBlock },
                tail: 'shut',
            },
            from: end + 1,
            values: [],
        };
    }
    const isStop = (end: number) => end - start === stop;
    const from = tagged ? propertiesAt(view, start, { ends: true }, isStop).at : start;
    const given = givenTo(
        line,
        from,
        key,
        false,
        siteOf(form, line.ends, line.last, tagged),
        glued,
    );
    if (given) {
        return { ...given, since: from };
    }
    // What is after an `=` is told as of a setting.
    if (form === 'flag' && from >= glued && !isKeySign(line.raw[from])) {
        const stop = plainWord(line.raw, from);
        if (stop === undefined) {
            const string = opening(view, from, { isShort });
            const isOpen = string && !closing(view, string.start, string.quote);
            const until: Until | undefined = isOpen
                ? { is: 'quote', key, quote: string.quote }
                : undefined;
            return { beyond: goingOn(until), from: at, hidden: from, values: [] };
        }
        // Of `-p"a b"` the rules know the first word alone.
        const word: Range = [from + 1, stop - 1];
        if (isQuote(line.raw[from]) && has(line.raw, '-', from - 2) && isReal(line.raw, word)) {
            return { from: stop, values: [word] };
        }
    }
    const string = opening(view, from, { apostrophe, backtick: true, isShort });
    if (string) {
        const { quote, start: first } = string;
        const closed = closing(view, first, quote);
        // A string that something is gone from goes whole, as it does where that took its line's end.
        const isCut = view.subarray(first, closed?.[0]).includes(GONE);
        if (!closed) {
            return {
                beyond: { until: { is: 'quote', key, quote } },
                from: end + 1,
                since: from,
                values: [[first, end]],
            };
        }
        const rest = isCut && closed[1] >= glued ? glue(line, closed[1], key) : undefined;
        // What does not read backticks as a string has the value go on to the blank, or in JSON to
        // the comma.
        const isWhole = isBacktick(quote.byte) && rest !== undefined && rest.hidden === undefined;
        const isOfValue = isYaml ? isOfItem : isLeft;
        const stop = isWhole ? run(view, isOfValue, closed[1]) : 0;
        const word: Range = [closed[1], back(view, isLast, stop, closed[1])];
        // A backslash in a string that is handed over may say more than one thing.
        const isEscaped = form === 'joined' && quote.level === 0 && isCut;
        // Nor is one between backticks a string to all that read it: what is after it may be of a key
        // within it.
        const isHidden =
            (isEscaped && line.raw.subarray(first, closed[0]).some(isBackslash)) ||
            (isCut && isBacktick(quote.byte) && namesMore(line.raw, first, closed[0]));
        return {
            beyond: goingOn(rest?.until),
            from: past(rest, closed[1], end),
            since: from,
            hidden: isHidden ? from : rest?.hidden,
            glued: rest?.end,
            values: [
                ...(isCut ? [[first, closed[0]] as const] : []),
                ...(stop > (rest?.end ?? stop) ? [word] : (rest?.values ?? [])),
            ],
        };
    }
    const isGone = view[from + Number(tagged === true && isProperty(view[from]))] === GONE;
    // A value that ends as a key does has the next word for that, but where a colon may end a sentence.
    const isRead = isGone && from >= glued;
    const mayHoldKey = !isYaml || from > start;
    const isNamed = form === 'flag' && isRead && isNameAt(line, from);
    const isKey = isNamed || (isRead && mayHoldKey && holdsKey(line, from, from > start));
    const rest = isRead ? glue(line, from, key) : undefined;
    const isNothing = from === end || has(view, '#', from);
    // What a flag is given is all of its word.
    const word = form === 'flag' && rest ? run(view, isWord, from) : from;
    const isArgument = word > from;
    // After an `=` a value that goes on below is all there is on its line.
    const isBelow = isNothing || (isGone && (isYaml || line.word <= from));
    const alone = !isYaml && !line.ends ? true : undefined;
    // What is gone is read once, where an anchor before it ends in a key of its own.
    const isOn = rest !== undefined || (!isGone && slashes === from);
    const on = isOn
        ? either(rest, gluedOn(line, key, from, { isArgument, mayHoldKey }))
        : undefined;
    return {
        beyond: {
            ...goingOn(on),
            ...(indent !== undefined &&
                isBelow && { lines: { key, indent, begun: isGone, alone }, tail: 'open' }),
        },
        from: past(rest, from, end),
        since: from,
        hidden: isKey ? from : rest?.hidden,
        glued: rest && Math.max(rest.end, word),
        values: [...(rest?.values ?? []), ...(word > from ? [[from, word] as const] : [])],
    };
}

/**
 * As `valueAt`, and hidden to the end of the line where a command gives the value, which is not read, or
 * where something is glued to an empty string.
 */
function opens(line: Line, at: number, opener: Opener, apostrophe: boolean, glued: number): Opened {
    const opened = valueAt(line, at, opener, apostrophe, glued);
    const from = opened.since ?? at;
    const { raw } = line;
    // No string begins with three backticks, so any more than one hold nothing, with a backslash before
    // them or not.
    const ticked = back(raw, isBackslash, run(raw, isOfTicks, from), from);
    const isHollow = raw.subarray(from, ticked).filter(isBacktick).length > 1;
    const isNone = raw[from + 1] === raw[from] && raw[from + 2] !== raw[from];
    const isGlued = isHollow
        ? isLeft(raw[ticked] ?? GONE)
        : isQuote(raw[from]) && isNone && opener.form !== 'yaml' && !isApart(raw[from + 2]);
    if (commandAt(raw, from) !== undefined || isGlued) {
        return { ...opened, hidden: from };
    }
    const next = opener.stop === undefined ? undefined : afterStop(line, at, opener.stop);
    return next === undefined ? opened : { ...opened, hidden: opened.hidden ?? next };
}

/**
 * Where what follows a key starts that stands in place of a tag or an anchor and ends `stop` after the
 * value at `at` starts, where that is a key or a flag again, or has a `#` after it. Each of them may be
 * the value of the one before, and what is after the last of any.
 */
function afterStop(line: Line, at: number, stop: number): number | undefined {
    const { view, raw } = line;
    const next = run(raw, isSpace, run(view, isSpace, at) + stop);
    const end = run(raw, isGiven, next);
    const isSigned = end > next && isKeySign(raw[end - 1]);
    const isNoted = has(raw, '#', run(raw, isSpace, end));
    return isSigned || isNoted || isNameAt(line, next) ? next : undefined;
}

/** `ranges` in order, with those that meet as one. */
function merged(ranges: readonly Range[]): Range[] {
    const all: Range[] = [];
    for (const [start, end] of ranges.toSorted(([one], [other]) => one - other)) {
        const last = all.at(-1);
        if (last && start <= last[1]) {
            all[all.length - 1] = [last[0], Math.max(last[1], end)];
        } else {
            all.push([start, end]);
        }
    }
    return all;
}

/** The `part` of `text` without the blanks around it, or nothing where it holds no more than those. */
function unblank(text: Uint8Array, [from, to]: Range, key: number): Part[] {
    const first = run(text, isSpace, from, to);
    return first < to ? [{ key, value: [first, back(text, isSpace, to, first)] }] : [];
}
