// Pseudo-localisation: a message written so that what an interface does wrong with a translation
// shows before there is one.
//
// Accented letters show the text that never went through the catalog, longer text shows where a
// layout clips, and brackets show where a sentence was put together from pieces or cut short. The
// message that is written is one of the syntax it was read in, with every argument, key, option
// and markup as its source writes it, byte for byte: only the text of a pattern is written anew,
// from what the reader read it as, with the escapes its syntax asks for. A tag in a text, such as
// `<b>`, is markup too, and is written as it was read.
//
// A plain message of Laravel is written the same way, segment by segment: the condition a segment
// begins with, the `|` between two and each `:name` are the source's own.
//
// A text whose placeholders none of these reads is written around the ranges its caller says to
// keep, and a message of any of them around those its caller found in its texts.
import {
    holdsControl,
    lossy,
    points,
    utf8,
    wellFormed,
    wholeWithin,
} from '@nightworksio/lunarlight-shared';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import type { Message as Told, Said, Says, Sentence } from '@nightworksio/lunarlight-said';
import { isAlphabetic, isAlphanumeric } from '@nightworksio/lunarlight-unicode';

import { isBlank, item } from './chars.ts';
import { type Tag, tagged } from './marks.ts';
import { type Syntax, Message, treeOf } from './message.ts';
import * as messages from './messages.ts';
import { type Pattern, type Select, type Text, MOST_BYTES } from './tree.ts';

/** Options that go together, by the name they have in every language. */
export type PseudoPreset = 'accented' | 'bracketed' | 'expanded';

/** Why a message that can be read is not written as a pseudo-localised one, by the name it has in every language. */
export type PseudoRefusedKind =
    | 'share_out_of_bounds'
    | 'bracket_too_long'
    | 'bracket_character'
    | 'pseudo_too_long'
    | 'keep_out_of_place';

/** The most a text is lengthened by, in 100: three times as long. */
const MOST_SHARE = 200;
/** The longest bracket, in bytes of UTF-8. */
const MOST_BRACKET_BYTES = 16;
/** What a text is lengthened with. */
const FILLER = '~';
/**
 * The characters a bracket may not hold, because MF1, MF2 or Laravel gives them a meaning in text
 * or at its start, or because they write a tag.
 */
const BRACKET_REFUSED = String.raw`{}#'\|.<>:`;
/** What `a` to `z` are written as, in that order. */
const LOWER = 'áƀçðéƒĝĥíĵķļɱñöþǫŕšţüṽŵẋýž';
/** What `A` to `Z` are written as, in that order. */
const UPPER = 'ÅƁÇÐÉƑĜĤÎĴĶĻṀÑÖÞǪŔŠŢÛṼŴẊÝŽ';

/** The white space that text is not lengthened for, so that the filler is written before what a text ends in of it. */
const BLANK = ' \t\n\r';

/** What PHP's `\s` is without Unicode: a space, and a tab to a carriage return. */
const SPACE = ' \t\n\v\f\r';

/** What Laravel's pattern lets a condition hold. */
const HELD = '0123456789-?*,.';

/** Whether `text` has one of the characters of `among` at `at`. */
function one(text: string, at: number, among: string): boolean {
    const character = text[at];
    return character !== undefined && among.includes(character);
}

/** Where `text` goes on after the characters of `among` it has from `at`. */
function past(text: string, at: number, among: string): number {
    let end = at;
    while (one(text, end, among)) {
        end++;
    }
    return end;
}

/**
 * How much of `segment`, a segment of a plain message of Laravel, is the condition it begins with,
 * and 0 where it begins with none: Laravel's pattern, a `{` or `[`, what a condition may hold, and
 * a `}` or `]`, with space before each. It is read once from its start, as the Rust crate reads
 * it, so that no text is read in more time than its length asks.
 */
function conditioned(segment: string): number {
    const open = past(segment, 0, SPACE);
    if (!one(segment, open, '{[')) {
        return 0;
    }
    const close = past(segment, past(segment, past(segment, open + 1, SPACE), HELD), SPACE);
    return one(segment, close, '}]') ? close + 1 : 0;
}

/** The code points of `_` and of `:`, which a name of Laravel is read by. */
const UNDERSCORE = 0x5f;
const COLON = 0x3a;

/**
 * Whether `code` goes on a name of Laravel: a letter or a digit of any script, or `_`. They are
 * `unicode`'s letters and digits, the Rust crate's, at its version of Unicode, where the engine's
 * own `\p{Alphabetic}` answers by the Unicode it was built with. The code point past the end of a
 * text, read as `NaN`, is none.
 */
function named(code: number): boolean {
    return isAlphanumeric(code) || code === UNDERSCORE;
}

/**
 * Where the placeholders of a Laravel message are, in their order, each from its colon to the end
 * of its name, as the Rust crate reads one: a colon that follows no letter, digit, `_` or colon, a
 * letter or `_` after it, and the letters, digits and `_` after that. So the colons of `10:30`,
 * `Class::method` and `Note:done` begin none.
 */
function laravelNames(text: string): Tag[] {
    const names: Tag[] = [];
    let alone = true;
    let at = 0;
    while (at < text.length) {
        const code = Number(text.codePointAt(at));
        const next = at + String.fromCodePoint(code).length;
        const first = Number(text.codePointAt(next));
        if (code === COLON && alone && (isAlphabetic(first) || first === UNDERSCORE)) {
            let end = next;
            while (named(Number(text.codePointAt(end)))) {
                end += String.fromCodePoint(Number(text.codePointAt(end))).length;
            }
            names.push([at, end]);
            // The last character of a name goes on one, so a colon right after it begins none.
            alone = false;
            at = end;
        } else {
            alone = !(named(code) || code === COLON);
            at = next;
        }
    }
    return names;
}

/** What each kind says. */
const SAID: Readonly<Record<PseudoRefusedKind, () => Told>> = {
    share_out_of_bounds: () => messages.pseudoShareOutOfBounds(MOST_SHARE),
    bracket_too_long: () => messages.pseudoBracketTooLong(MOST_BRACKET_BYTES),
    bracket_character: () => messages.pseudoBracketCharacter(BRACKET_REFUSED),
    pseudo_too_long: () => messages.pseudoTooLong(MOST_BYTES),
    keep_out_of_place: messages.pseudoKeepOutOfPlace,
};

/** What options past a bound mean, and what to do about them. */
function pastBounds(): readonly [Sentence, Sentence] {
    return [messages.explainedPseudoOptions(), messages.explainedPseudoBounds()];
}

/** What each kind means, and what to do about it. */
const EXPLAINED: Readonly<Record<PseudoRefusedKind, () => readonly [Sentence, Sentence]>> = {
    share_out_of_bounds: pastBounds,
    bracket_too_long: pastBounds,
    bracket_character: pastBounds,
    pseudo_too_long: () => [messages.explainedPseudoLonger(), messages.explainedPseudoShorten()],
    keep_out_of_place: () => [messages.explainedTextUnwritten(), messages.explainedPseudoOrder()],
};

/** The options of each preset: whether letters are accented, the share, and the brackets. */
const PRESETS: Readonly<Record<PseudoPreset, readonly [boolean, number, string, string]>> = {
    accented: [true, 0, '', ''],
    bracketed: [false, 0, '[', ']'],
    expanded: [true, 40, '[', ']'],
};

/**
 * Options of a {@link Pseudo} past their bounds, a message it would write longer than one that is
 * read, or a range to keep out of its place.
 */
export class PseudoRefused extends Error implements Explain, Says {
    override readonly name = 'PseudoRefused';
    /** What it says, in no language. */
    readonly said: Said;
    /** Why, by the name it has in every language. */
    readonly kind: PseudoRefusedKind;
    readonly #message: Told;

    /** @internal */
    constructor(kind: PseudoRefusedKind) {
        const message = SAID[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.#message = message;
    }

    /** The options are the application's own, and a message too long to be written is one to lengthen by less. */
    explain(code: Code): Problem {
        const [means, todo] = EXPLAINED[this.kind]();
        return Problem.saying(code, messages.explainedPseudoWhat(), means, todo).withDetail(
            this.#message,
        );
    }
}

/**
 * How a message is written as a pseudo-localised one.
 *
 * ```ts
 * Pseudo.preset('expanded').write('Hello {name}!', 'mf1');
 * // '[Ĥéļļö~~ {name}!~]'
 * ```
 */
export class Pseudo {
    /** The most a text is lengthened by, in 100: three times as long. */
    static readonly MOST_SHARE: number = MOST_SHARE;
    /** The longest bracket, in bytes of UTF-8. */
    static readonly MOST_BRACKET_BYTES: number = MOST_BRACKET_BYTES;
    /** What a text is lengthened with. */
    static readonly FILLER: string = FILLER;
    /**
     * The characters a bracket may not hold, because MF1, MF2 or Laravel gives them a meaning in
     * text or at its start, or because they write a tag.
     */
    static readonly BRACKET_REFUSED: string = BRACKET_REFUSED;
    /** What `a` to `z` are written as, in that order. */
    static readonly LOWER: string = LOWER;
    /** What `A` to `Z` are written as, in that order. */
    static readonly UPPER: string = UPPER;

    /** Whether letters are accented. */
    readonly accents: boolean;
    /** The share in 100 each text is lengthened by. */
    readonly share: number;
    /** What is written before all a message says. */
    readonly open: string;
    /** What is written after all a message says. */
    readonly close: string;

    /**
     * Options of the caller's own: whether letters are accented, the `share` in 100 each text is
     * lengthened by, and what is written before and after all a message says. An empty bracket
     * writes none. Half a character of a bracket is U+FFFD, as it is in a message.
     *
     * @throws {@link PseudoRefused} for a share that is no whole number from 0 to
     * {@link Pseudo.MOST_SHARE}, and then, of `open` first, for a bracket longer than
     * {@link Pseudo.MOST_BRACKET_BYTES} or with a character of {@link Pseudo.BRACKET_REFUSED} or a
     * control character
     */
    constructor(accents: boolean, share: number, open: string, close: string) {
        if (!wholeWithin(share, 0, MOST_SHARE)) {
            throw new PseudoRefused('share_out_of_bounds');
        }
        const brackets: readonly [string, string] = [wellFormed(open), wellFormed(close)];
        for (const bracket of brackets) {
            if (utf8(bracket).length > MOST_BRACKET_BYTES) {
                throw new PseudoRefused('bracket_too_long');
            }
            if (Array.from(bracket).some(refused)) {
                throw new PseudoRefused('bracket_character');
            }
        }
        this.accents = accents;
        this.share = share;
        this.open = brackets[0];
        this.close = brackets[1];
    }

    /**
     * The options a preset names: `accented` is accented letters alone, so that the text reads as
     * it did and is as long; `bracketed` is `[` and `]` alone, so that the text is the source's and
     * only its ends show; `expanded` is accented letters, text longer by 40 in 100, and `[` and `]`.
     *
     * @throws RangeError for another name
     */
    static preset(name: PseudoPreset): Pseudo {
        // A caller in JavaScript may give any text.
        const asked: string = name;
        if (!Object.hasOwn(PRESETS, asked)) {
            throw new RangeError(`${asked} is no preset`);
        }
        return new Pseudo(...PRESETS[name]);
    }

    /**
     * `text`, a message in `syntax`, written as a pseudo-localised message in the same syntax.
     *
     * - Each text of a pattern has its `a` to `z` and `A` to `Z` written as {@link Pseudo.LOWER}
     *   and {@link Pseudo.UPPER} write them. Every other character stays, so text in another
     *   script is as it was, and is lengthened and bracketed like any other.
     * - A tag in the text, such as `<b>` or `<a href="{url}">`, is written as it is from its `<`
     *   to its `>`, as {@link Message.compare} finds it, and is none of the characters below.
     * - Each text is lengthened by itself, so that every variant grows: for its characters that
     *   are no space, tab, line feed or carriage return, {@link Pseudo.FILLER} is written the
     *   share of their number times, rounded up, after the last of them.
     * - The brackets go around all that is said at once: the whole pattern, and in a `.match` of
     *   MF2 the pattern of each variant.
     *
     * What is written reads back as a message with the same arguments, variants and markup, and
     * the texts above. Written again, it has the same accents, and is lengthened and bracketed
     * once more.
     *
     * @throws {@link Unreadable} with every error, for a message {@link Message.parse} refuses
     * @throws RangeError for another syntax
     * @throws {@link PseudoRefused} for a message that would be written longer than
     * {@link Message.MOST_BYTES}
     */
    write(text: string, syntax: Syntax = 'mf2'): string {
        return this.writeKeeping(text, [], syntax);
    }

    /**
     * `text`, a message in `syntax`, written as {@link Pseudo.write} writes it, but for the
     * characters of its texts within the ranges of its bytes to `keep`: what its caller found that
     * neither MF1 nor MF2 reads, as an entity of HTML or a placeholder of another syntax inside the
     * text. A range is as {@link Pseudo.keeping} takes it.
     *
     * - What is kept is written as it is read, with the escapes of the syntax, and is not
     *   lengthened for.
     * - A character is kept where a range holds the byte the source writes it at: after the `\`
     *   that escapes it in MF2, and the first of two apostrophes in MF1. A range may reach over
     *   arguments and markup, which are written as they are in any case.
     *
     * Two ranges may touch, and an empty one keeps nothing.
     *
     * ```ts
     * Pseudo.preset('expanded').writeKeeping('Hi &amp; {name}', [[3, 8]], 'mf1');
     * // '[Ĥí~ &amp; {name}]'
     * ```
     *
     * @throws {@link Unreadable} with every error, for a message {@link Message.parse} refuses
     * @throws RangeError for another syntax
     * @throws {@link PseudoRefused} then for a range that is out of order, past the end of the
     * text or within one of its characters, and then for a message that would be written longer
     * than {@link Message.MOST_BYTES}
     */
    writeKeeping(
        text: string,
        keep: readonly (readonly [start: number, end: number])[],
        syntax: Syntax = 'mf2',
    ): string {
        const tree = treeOf(Message.parse(text, syntax));
        placed(wellFormed(text), keep);
        const writer = new Writer(this, tree.mf2, utf8(text), keep);
        writer.message(tree.pattern);
        return bounded(writer.written);
    }

    /**
     * `text`, a plain message of Laravel, written as a pseudo-localised one: what `__` and
     * `trans_choice` take.
     *
     * - Each segment is written by itself, as each text of {@link Pseudo.write} is: accented,
     *   lengthened and with its tags as they are. The `|` between two segments and the condition
     *   one begins with, as `{0}` and `[2,*]`, are the source's own.
     * - A placeholder, a `:name` as the Rust crate reads one, is written as it is and is not
     *   lengthened for, in whatever case the name is written. A colon that begins none, as that of
     *   `10:30` and `Note:done`, is text.
     * - The brackets go around what each segment says, within the white space it begins and ends
     *   with, which Laravel trims. A segment without a condition that would begin with one in its
     *   brackets, as `5` in `[` and `]`, is written without them.
     * - A bracket is left out where it would make another placeholder of the one next to it: the
     *   opening one that ends with a letter, a digit or `_` before a segment that begins with a
     *   placeholder, and the closing one that begins so after a segment that ends with a
     *   placeholder or a colon.
     *
     * What is written has the segments, the conditions and the placeholders of its source, no more
     * and no fewer, and written again it has the same accents, and is lengthened and bracketed
     * once more.
     *
     * @throws {@link PseudoRefused} for a message longer than {@link Message.MOST_BYTES}, or one
     * that would be written longer
     */
    laravel(text: string): string {
        return this.laravelKeeping(text, []);
    }

    /**
     * `text`, a plain message of Laravel, written as {@link Pseudo.laravel} writes it, but for the
     * ranges of its bytes to `keep`: what its caller found that Laravel does not read, as an entity
     * of HTML or a placeholder of another syntax inside a segment. A range is as
     * {@link Pseudo.keeping} takes it.
     *
     * What is kept of what a segment says is written as it is, and is not lengthened for. The
     * brackets go where {@link Pseudo.laravel} puts them. A range may reach over a condition or a
     * `|`, which are written as they are in any case.
     *
     * Two ranges may touch, and an empty one keeps nothing.
     *
     * ```ts
     * Pseudo.preset('expanded').laravelKeeping('Hi %s, :name', [[3, 5]]);
     * // '[Ĥí %s,~~ :name]'
     * ```
     *
     * @throws {@link PseudoRefused} for a message longer than {@link Message.MOST_BYTES}; then for
     * a range that is out of order, past the end of the text or within one of its characters; and
     * then for a message that would be written longer
     */
    laravelKeeping(text: string, keep: readonly (readonly [start: number, end: number])[]): string {
        const source = bounded(wellFormed(text));
        placed(source, keep);
        // Where each segment starts in the bytes of the source, after the `|` before it.
        let start = 0;
        const written = source.split('|').map((segment) => {
            const condition = conditioned(segment);
            const opening = segment.slice(0, condition);
            // A condition is of ASCII alone, so its bytes are its characters.
            const kept = within(keep, start + condition, start + utf8(segment).length);
            start += utf8(segment).length + 1;
            return opening + this.#segment(segment.slice(condition), condition === 0, kept);
        });
        return bounded(written.join('|'));
    }

    /**
     * `text`, in a syntax neither {@link Pseudo.write} nor {@link Pseudo.laravel} reads, written as
     * a pseudo-localised one around the ranges to `keep`: the placeholders its caller found, as
     * i18next's `{{name}}` or Android's `%1$s`. A range is the first of its bytes in UTF-8 and the
     * one after its last, as every place in a message is.
     *
     * - What is kept is written as it is, is not lengthened for and is not read, so a `<` or `>` in
     *   it neither begins nor ends a tag.
     * - The rest is one text, accented and lengthened once however many ranges are in it, with its
     *   tags as they are. A tag may have ranges within it, as `<a href="{{url}}">` has.
     * - The brackets go around the whole of it.
     *
     * Two ranges may touch, and an empty one keeps nothing.
     *
     * ```ts
     * Pseudo.preset('expanded').keeping('Hello {{name}}!', [[6, 14]]);
     * // '[Ĥéļļö {{name}}!~~~]'
     * ```
     *
     * @throws {@link PseudoRefused} for a text longer than {@link Message.MOST_BYTES}; then for a
     * range that is out of order, past the end of the text or within one of its characters; and
     * then for a text that would be written longer than that
     */
    keeping(text: string, keep: readonly (readonly [start: number, end: number])[]): string {
        const source = bounded(wellFormed(text));
        const kept = placed(source, keep);
        // What is between two ranges, as the texts of a pattern are between its values.
        const starts = [0, ...kept.map(([, end]) => end)];
        const between = starts.map((start, at): Text => ({
            type: 'text',
            text: source.slice(start, kept[at]?.[0]),
            start: 0,
            end: 0,
        }));
        const found = tagged(between);
        const tags = starts.flatMap((start, at) =>
            (found.get(at) ?? []).map((tag): Tag => [start + tag[0], start + tag[1]]),
        );
        const body = lengthened(this, source, [...kept, ...tags]).join('');
        return bounded(this.open + body + this.close);
    }

    /**
     * What a segment of Laravel says, as it is written, but for the ranges of its bytes to `keep`.
     * `bare` is whether it begins with no condition, so that what it is written as may not begin
     * with one either.
     */
    #segment(text: string, bare: boolean, keep: readonly Tag[]): string {
        const start = past(text, 0, SPACE);
        const rest = text.slice(start);
        // From the end by hand: a pattern that ends there is tried from every space before it.
        let end = rest.length;
        while (one(rest, end - 1, SPACE)) {
            end--;
        }
        const said = rest.slice(0, end);
        const lead = text.slice(0, start);
        const tail = rest.slice(said.length);
        const tags = tagged([{ type: 'text', text: said, start: 0, end: 0 }]).get(0) ?? [];
        const names = laravelNames(said);
        // A letter, a digit or `_` before a colon makes text of a placeholder, and one after a name
        // or a colon makes another of it.
        const first = names[0]?.[0] === 0;
        const last = names.at(-1)?.[1] === said.length || said.endsWith(':');
        const open =
            first && named(Number(Array.from(this.open).at(-1)?.codePointAt(0))) ? '' : this.open;
        const close = last && named(Number(this.close.codePointAt(0))) ? '' : this.close;
        // What is kept of the segment that lies in what it says. White space is of ASCII alone, so
        // the bytes before what it says are its characters.
        const bytes = utf8(said).length;
        const cut = (place: number): number => Math.min(Math.max(place - start, 0), bytes);
        const kept = placed(
            said,
            keep.map(([from, to]): Tag => [cut(from), cut(to)]),
        );
        const body = lengthened(this, said, [...tags, ...names, ...kept]).join('');
        const bracketed = lead + open + body + close + tail;
        return bare && conditioned(bracketed) > 0 ? lead + body + tail : bracketed;
    }
}

/** What was written, where it is no longer than a message that is read. */
function bounded(written: string): string {
    if (utf8(written).length > MOST_BYTES) {
        throw new PseudoRefused('pseudo_too_long');
    }
    return written;
}

/**
 * The ranges of bytes to `keep`, as places in `text`. One that is out of order, past the end or
 * within a character is refused.
 */
function placed(text: string, keep: readonly Tag[]): Tag[] {
    // Where in the text each character starts, by the bytes before it, and where the text ends.
    const places = new Map<number, number>([[0, 0]]);
    let bytes = 0;
    let at = 0;
    for (const next of text) {
        bytes += utf8(next).length;
        at += next.length;
        places.set(bytes, at);
    }
    let until = 0;
    return keep.map((range): Tag => {
        const [start, end] = [places.get(range[0]), places.get(range[1])];
        if (start === undefined || end === undefined || start < until || end < start) {
            throw new PseudoRefused('keep_out_of_place');
        }
        until = end;
        return [start, end];
    });
}

/**
 * The ranges of `keep`, which are in order, cut to the bytes from `start` to `end` of the text and
 * read from `start`. One that lies outside them is cut to nothing, which keeps nothing, so they
 * stay in order.
 */
function within(keep: readonly Tag[], start: number, end: number): Tag[] {
    return keep.map(([from, to]): Tag => [
        Math.max(from, start) - start,
        Math.min(to, end) - start,
    ]);
}

/**
 * Where in `text`, a text a pattern holds, are the characters the source writes within the ranges
 * of `keep`, where `written` is what the source writes `text` as, with its escapes: each character
 * at the first byte of `written` from the one before that holds it. An escape only adds characters,
 * so each of `text` is found in `written` in turn. The ranges are in order, so they are read beside
 * the characters, once.
 */
function keptIn(text: string, written: string, keep: readonly Tag[]): Tag[] {
    const characters = Array.from(text);
    let next = 0;
    let place = 0;
    let ahead = 0;
    let at = 0;
    const kept: Tag[] = [];
    for (const source of written) {
        const character = characters[next];
        if (source === character) {
            // A range that ends before the character keeps none of what is after it.
            while ((keep[ahead]?.[1] ?? Number.POSITIVE_INFINITY) <= place) {
                ahead++;
            }
            // What is left ends after the character, so the next range holds it where it starts by it.
            const range = keep[ahead];
            if (range !== undefined && range[0] <= place) {
                kept.push([at, at + character.length]);
            }
            at += character.length;
            next++;
        }
        // The place of the next character in what the source writes, as the bytes before it.
        place += utf8(source).length;
    }
    return kept;
}

/** Whether a bracket may not hold it. */
function refused(character: string): boolean {
    return holdsControl(character) || BRACKET_REFUSED.includes(character);
}

/** What each letter of ASCII is written as, by the letter. */
const ACCENTS: ReadonlyMap<string, string> = new Map(
    Array.from(LOWER + UPPER, (written, at): [string, string] => [
        item('abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ', at, written),
        written,
    ]),
);

/** The letter as it is accented, and every other character as it is. */
function accented(character: string): string {
    return ACCENTS.get(character) ?? character;
}

/** What is kept after the last range: nothing, as no text goes on that far. */
const NO_MORE: Tag = [Number.POSITIVE_INFINITY, 0];

/**
 * A text accented and lengthened, but for what of it is `kept`: the tags and names in it, in any
 * order. The filler is after the last character it is written for, so before the white space, the
 * tag and the name a text ends in.
 */
function lengthened(options: Pseudo, text: string, kept: readonly Tag[]): string[] {
    const { accents, share } = options;
    const plain: string[] = [];
    // Where the text is read, how many of its characters are lengthened for, and where in what is
    // written the last of them ends.
    let at = 0;
    let counted = 0;
    let last = 0;
    // The text and what is kept of it are read side by side, so that a text of nothing but names
    // takes no more time than its length asks.
    const ranges = kept.toSorted(([one], [other]) => one - other);
    let ahead = 0;
    let until = 0;
    for (const next of text) {
        for (; item(ranges, ahead, NO_MORE)[0] <= at; ahead++) {
            until = Math.max(until, item(ranges, ahead, NO_MORE)[1]);
        }
        const within = at < until;
        const said = !within && !BLANK.includes(next);
        plain.push(accents && !within ? accented(next) : next);
        if (said) {
            counted++;
            last = plain.length;
        }
        at += next.length;
    }
    const filler = Array.from(FILLER.repeat(Math.ceil((counted * share) / 100)));
    plain.splice(last, 0, ...filler);
    return plain;
}

/**
 * Whether `#` is the number in the variants of this choice, as it is in those of a plural of MF1,
 * and so is no text there unless it is quoted. Its first selector tells: a choice of MF1 is by
 * text or by a number, and never by both.
 */
function counts(select: Select): boolean {
    const called = select.selectors[0]?.function;
    return called !== undefined && called.name !== 'string';
}

/**
 * The text as MF1 writes it: each run of `{`, `}`, and `#` where it is the number, between
 * apostrophes, and an apostrophe twice.
 */
function quoted(text: readonly string[], hash: boolean): string {
    let written = '';
    let within = false;
    for (const character of text) {
        const syntax = character === '{' || character === '}' || (hash && character === '#');
        if (character === "'") {
            written += "'";
        } else if (syntax !== within) {
            written += "'";
            within = syntax;
        }
        written += character;
    }
    return within ? `${written}'` : written;
}

/** The text as MF2 writes it: a `\` before each `\`, `{` and `}`. */
function escaped(text: readonly string[]): string {
    return text
        .map((character) => (String.raw`\{}`.includes(character) ? `\\${character}` : character))
        .join('');
}

/** The source, and what is written of it so far: all of it before where it was left. */
class Writer {
    written = '';
    #at = 0;
    readonly #options: Pseudo;
    readonly #mf2: boolean;
    readonly #source: Uint8Array;
    /** The ranges of the source's bytes whose characters are kept. */
    readonly #keep: readonly Tag[];

    constructor(options: Pseudo, mf2: boolean, source: Uint8Array, keep: readonly Tag[]) {
        this.#options = options;
        this.#mf2 = mf2;
        this.#source = source;
        this.#keep = keep;
    }

    /** Writes the source as it is, from where it was left to `to`. */
    keep(to: number): void {
        this.written += lossy(this.#source.subarray(this.#at, to));
        this.#at = to;
    }

    /**
     * The whole message. A `.match` of MF2 says one of its variants, so each has the brackets; an
     * MF1 message says its own pattern with one variant of each choice in it, so the brackets are
     * its own alone.
     */
    message(pattern: Pattern): void {
        const [only] = pattern;
        if (this.#mf2 && only?.type === 'select') {
            for (const variant of only.variants) {
                // A variant ends with the `}}` of its pattern.
                this.said(variant.pattern, variant.end - 2);
            }
        } else {
            // A pattern in `{{` and `}}` ends the message, with at most white space after it; any
            // other is the whole of the text.
            const source = lossy(this.#source);
            const end = points(source).findLastIndex((next) => !isBlank(next)) + 1;
            const said = utf8(Array.from(source).slice(0, end).join('')).length;
            this.said(pattern, Math.max(said - 2, 0));
        }
        this.keep(this.#source.length);
    }

    /**
     * A pattern that is all that is said, within the brackets. `empty` is where it is when it has
     * no part to tell that by.
     */
    said(pattern: Pattern, empty: number): void {
        this.keep(pattern[0]?.start ?? empty);
        this.written += this.#options.open;
        this.pattern(pattern, false);
        this.keep(pattern.at(-1)?.end ?? empty);
        this.written += this.#options.close;
    }

    /** The texts of a pattern, and of the variants in it. `hash` is whether `#` is the number there. */
    pattern(pattern: Pattern, hash: boolean): void {
        const tags = tagged(pattern);
        for (const [at, part] of pattern.entries()) {
            if (part.type === 'text') {
                const kept = within(this.#keep, part.start, part.end);
                const source = lossy(this.#source.subarray(part.start, part.end));
                const found = keptIn(part.text, source, kept);
                this.keep(part.start);
                this.written += this.text(part.text, hash, [...(tags.get(at) ?? []), ...found]);
                this.#at = part.end;
            } else if (part.type === 'select') {
                const counted = counts(part);
                for (const variant of part.variants) {
                    this.pattern(variant.pattern, counted);
                }
            }
        }
    }

    /**
     * A text as it is written: accented and lengthened but for its `tags`, and with the escapes of
     * the syntax.
     */
    text(text: string, hash: boolean, tags: readonly Tag[]): string {
        const plain = lengthened(this.#options, text, tags);
        return this.#mf2 ? escaped(plain) : quoted(plain, hash);
    }
}
