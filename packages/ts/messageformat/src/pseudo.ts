// Pseudo-localisation: a message written so that what an interface does wrong with a translation
// shows before there is one.
//
// Accented letters show the text that never went through the catalog, longer text shows where a
// layout clips, and brackets show where a sentence was put together from pieces or cut short. The
// message that is written is one of the syntax it was read in, with every argument, key, option
// and markup as its source writes it, byte for byte: only the text of a pattern is written anew,
// from what the reader read it as, with the escapes its syntax asks for. A tag in a text, such as
// `<b>`, is markup too, and is written as it was read.
import { holdsControl, lossy, points, utf8, wholeWithin } from '@nightworksio/lunarlight-bytes';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';

import { isBlank, item, whole } from './chars.ts';
import { type Tag, tagged } from './marks.ts';
import { type Syntax, Message, treeOf } from './message.ts';
import { type Pattern, type Select, MOST_BYTES } from './tree.ts';

/** Options that go together, by the name they have in every language. */
export type PseudoPreset = 'accented' | 'bracketed' | 'expanded';

/** Why a message that can be read is not written as a pseudo-localised one, by the name it has in every language. */
export type PseudoRefusedKind =
    'share_out_of_bounds' | 'bracket_too_long' | 'bracket_character' | 'pseudo_too_long';

/** The most a text is lengthened by, in 100: three times as long. */
const MOST_SHARE = 200;
/** The longest bracket, in bytes of UTF-8. */
const MOST_BRACKET_BYTES = 16;
/** What a text is lengthened with. */
const FILLER = '~';
/**
 * The characters a bracket may not hold, because MF1 or MF2 gives them a meaning in text or at its
 * start, or because they write a tag.
 */
const BRACKET_REFUSED = String.raw`{}#'\|.<>`;
/** What `a` to `z` are written as, in that order. */
const LOWER = 'áƀçðéƒĝĥíĵķļɱñöþǫŕšţüṽŵẋýž';
/** What `A` to `Z` are written as, in that order. */
const UPPER = 'ÅƁÇÐÉƑĜĤÎĴĶĻṀÑÖÞǪŔŠŢÛṼŴẊÝŽ';

/** The white space that text is not lengthened for, so that the filler is written before what a text ends in of it. */
const BLANK = ' \t\n\r';

/** What each kind says. */
const WORDS: Readonly<Record<PseudoRefusedKind, string>> = {
    share_out_of_bounds: `the text is lengthened by ${MOST_SHARE} in 100 at most`,
    bracket_too_long: `a bracket is ${MOST_BRACKET_BYTES} bytes at most`,
    bracket_character: `a bracket holds no control character and none of ${BRACKET_REFUSED}`,
    pseudo_too_long: `the pseudo-localised message is longer than ${MOST_BYTES} bytes`,
};

/** The options of each preset: whether letters are accented, the share, and the brackets. */
const PRESETS: Readonly<Record<PseudoPreset, readonly [boolean, number, string, string]>> = {
    accented: [true, 0, '', ''],
    bracketed: [false, 0, '[', ']'],
    expanded: [true, 40, '[', ']'],
};

/**
 * Options of a {@link Pseudo} past their bounds, or a message it would write longer than one that
 * is read.
 */
export class PseudoRefused extends Error implements Explain {
    override readonly name = 'PseudoRefused';
    /** Why, by the name it has in every language. */
    readonly kind: PseudoRefusedKind;

    /** @internal */
    constructor(kind: PseudoRefusedKind) {
        super(WORDS[kind]);
        this.kind = kind;
    }

    /** The options are the application's own, and a message too long to be written is one to lengthen by less. */
    explain(code: Code): Problem {
        const [means, todo]: readonly [string, string] =
            this.kind === 'pseudo_too_long'
                ? [
                      'What would be written is longer than a message that is read.',
                      'Lengthen it by a smaller share, or make several messages of it.',
                  ]
                : [
                      'No message is written with these options.',
                      'Give a share and brackets within their bounds, and brackets without a character a message gives a meaning.',
                  ];
        return new Problem(
            code,
            'A message could not be written as a pseudo-localised one.',
            means,
            todo,
            this.message,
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
     * The characters a bracket may not hold, because MF1 or MF2 gives them a meaning in text or at
     * its start, or because they write a tag.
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
        const brackets: readonly [string, string] = [whole(open), whole(close)];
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
        const tree = treeOf(Message.parse(text, syntax));
        const writer = new Writer(this, tree.mf2, utf8(text));
        writer.message(tree.pattern);
        if (utf8(writer.written).length > MOST_BYTES) {
            throw new PseudoRefused('pseudo_too_long');
        }
        return writer.written;
    }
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

    constructor(options: Pseudo, mf2: boolean, source: Uint8Array) {
        this.#options = options;
        this.#mf2 = mf2;
        this.#source = source;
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
                this.keep(part.start);
                this.written += this.text(part.text, hash, tags.get(at) ?? []);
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
     * the syntax. The filler is after the last character it is written for, so before the white
     * space and the tag a text ends in.
     */
    text(text: string, hash: boolean, tags: readonly Tag[]): string {
        const { accents, share } = this.#options;
        const plain: string[] = [];
        // Where the text is read, how many of its characters are lengthened for, and where in
        // what is written the last of them ends.
        let at = 0;
        let counted = 0;
        let last = 0;
        for (const next of text) {
            const within = tags.some(([start, end]) => start <= at && at < end);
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
        return this.#mf2 ? escaped(plain) : quoted(plain, hash);
    }
}
