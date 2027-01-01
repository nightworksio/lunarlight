// Every address a player might find in a text, whether or not the text is a playlist.
//
// `read` refuses what RFC 8216 refuses, and finds the addresses the RFC says are there. A proxy in
// front of a server that writes its playlists its own way has another question: players take more
// than the RFC does, a text that is refused plays nowhere, and an address that is left as it is goes
// around the proxy. So here nothing of how the text is written is refused, and whatever any player
// may take for an address is one:
//
// - each line that is not blank and opens with no `#`, without the spaces, the tabs and the byte
//   order mark around it;
// - in each line that opens with `#EXT` in any case, a tag known or not, each quoted value of an
//   attribute named `URI`, in any case, or with a name that ends in `-URI`, as `SERVER-URI` and
//   `X-ASSET-URI` do, and of `X-ASSET-LIST`.
//
// So it finds every address `read` finds in a playlist it reads, and others beside them. An address
// that is not quoted where one is asked for, and one in a comment, is none.
//
// A line ends at a lone `\r` too, since a player that ends one there finds an address after it, and
// one that does not reads a part of a line that was no address to it.

import { resolve } from '@nightworksio/lunarlight-http';
import { type Range, linesIn } from '@nightworksio/lunarlight-lines';
import { inspectedAs } from '@nightworksio/lunarlight-secret';
import { byteLength, lossy, upper, utf8 } from '@nightworksio/lunarlight-shared';

import { PlaylistError } from './error.ts';
import type { Limits } from './limits.ts';
import { Options } from './options.ts';
import { Address, type Role } from './playlist.ts';
import { DEFINE, VARIANT, based, decoded } from './read.ts';
import { Variables, queryParameter, substituted } from './variables.ts';
import { rewritten } from './write.ts';

/** What is read off both ends of a line. */
const AROUND: ReadonlySet<string | undefined> = new Set([' ', '\t', '\uFEFF']);

const SPACE = 0x20;
const TAB = 0x09;
const QUOTE = 0x22;
const EQUALS = 0x3d;

/** The bytes an attribute's name is written in, in either case. */
const NAMING: ReadonlySet<number> = new Set(
    utf8('ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-'),
);

/**
 * Every address of a text, as {@link readEvery} finds them.
 *
 * They may carry tokens, so its text is held in a private field, and Node's inspector and its JSON
 * say how many there are, and nothing of what they say.
 */
export class Every {
    readonly #text: string;
    readonly #bytes: Uint8Array;
    readonly #limits: Limits;
    /**
     * Every address, in the order they are written. One that is an attribute names its tag and
     * itself in capitals.
     */
    readonly addresses: readonly Address[];

    /** @internal */
    constructor(text: string, bytes: Uint8Array, addresses: readonly Address[], limits: Limits) {
        this.#text = text;
        this.#bytes = bytes;
        this.#limits = limits;
        this.addresses = addresses;
    }

    /** The text they were found in. */
    get text(): string {
        return this.#text;
    }

    /**
     * The text with each address `replace` gives a new one for written as that, and every other byte
     * as it was read, as `Playlist.rewrite` writes a playlist.
     *
     * @throws {PlaylistError} as `Playlist.rewrite`
     */
    rewrite(replace: (address: Address) => string | undefined): string {
        return rewritten(this.#bytes, this.addresses, this.#limits.mostBytes(), replace);
    }

    /** How many addresses there are. */
    toJSON(): { readonly addresses: number } {
        return { addresses: this.addresses.length };
    }
}

inspectedAs(Every, 'Every', (every) => every.toJSON());

/**
 * Every address a player might find in `text`, or in its bytes, whether or not it is a playlist,
 * within `options`: each line that is no tag and no comment, and each quoted `URI` of a tag, known or
 * not.
 *
 * A variable is replaced where the text defines it on an earlier line, as `read` replaces one, and an
 * address that refers to one it does not define, or whose variables hold nothing, is given as it is
 * written. The role of a line is `variant` where it is the first after an `EXT-X-STREAM-INF`.
 *
 * ```ts
 * readEvery('#EXT-X-SUBS:uri="en.vtt"\nseg.ts').rewrite((address) => `/proxy/${address.line}`);
 * // '#EXT-X-SUBS:uri="/proxy/1"\n/proxy/2'
 * ```
 *
 * @throws {PlaylistError} only for what bounds the work, or leaves no text to write again:
 * `too_large`; `too_many_lines`, for which each address of a tag past its first counts as a line;
 * `too_expanded`; `encoding`; and `relative_base`
 */
export function readEvery(text: Uint8Array | string, options: Options = new Options()): Every {
    const bytes = typeof text === 'string' ? utf8(text) : text;
    const limits = options.limits();
    const read = decoded(bytes, limits);
    const finder = new Finder(bytes, options, based(options, bytes));
    for (const line of linesIn(bytes, 'all')) {
        // The empty line after the last line end is no line.
        if (line.number > 1 && line.whole[0] === line.whole[1]) {
            break;
        }
        finder.counted(line.number, line.whole[0]);
        finder.line(line.number, line.content);
    }
    return new Every(read, bytes, finder.addresses, limits);
}

/** A quoted value of a tag: its attribute's name, and what is between its quotes. */
interface Quoted {
    readonly name: Range;
    readonly inside: Range;
}

/** What is held between one line and the next. */
class Finder {
    readonly #bytes: Uint8Array;
    readonly #options: Options;
    readonly #base: string | undefined;
    /** The bytes references may still add. */
    readonly #budget: { left: number };
    readonly #variables = Variables.growing();
    readonly addresses: Address[] = [];
    /** Whether the next line that is an address is a variant's. */
    #variant = false;
    /** How many addresses stood in a tag beside another. */
    #beside = 0;

    constructor(bytes: Uint8Array, options: Options, base: string | undefined) {
        this.#bytes = bytes;
        this.#options = options;
        this.#base = base;
        this.#budget = { left: options.limits().mostExpanded() };
    }

    #slice([start, end]: Range): string {
        return lossy(this.#bytes.subarray(start, end));
    }

    /**
     * Holds the lines up to `line`, and the addresses that count as one, to the most there may be.
     * Without the addresses, a long line of short ones would be answered with the playlist's own
     * address once for each.
     */
    counted(line: number, at: number): void {
        const most = this.#options.limits().mostLines();
        if (line + this.#beside > most) {
            throw new PlaylistError('too_many_lines', this.#bytes, at, most);
        }
    }

    /** One line, as its content `span` holds it. */
    line(line: number, span: Range): void {
        const content = this.#slice(span);
        let [first, last] = [0, content.length];
        while (AROUND.has(content[first])) {
            first += 1;
        }
        while (last > first && AROUND.has(content[last - 1])) {
            last -= 1;
        }
        const written = content.slice(first, last);
        if (written === '') {
            return;
        }
        const start = span[0] + byteLength(content.slice(0, first));
        const end = start + byteLength(written);
        if (!written.startsWith('#')) {
            const role = this.#variant ? 'variant' : 'segment';
            this.#variant = false;
            this.#found(line, [start, end], role);
        } else if (upper(written.slice(0, 4)) === '#EXT') {
            this.#tag(line, [start, end], written);
        }
    }

    /** The tag at `span`, which is `written`, and whose first character is its `#`. */
    #tag(line: number, span: Range, written: string): void {
        const length = written.search(/[: \t]/u);
        const named = length === -1 ? written : written.slice(0, length);
        const tag = upper(named.slice(1));
        const values = quotedIn(this.#bytes, span[0] + byteLength(named), span[1]);
        if (tag === VARIANT) {
            this.#variant = true;
        }
        if (tag === DEFINE) {
            this.#define(values);
        }
        let first = true;
        for (const { name, inside } of values) {
            const attribute = upper(this.#slice(name));
            if (inside[0] === inside[1] || !isAddress(attribute)) {
                continue;
            }
            if (!first) {
                this.#beside += 1;
                this.counted(line, inside[0]);
            }
            first = false;
            this.#found(line, inside, 'attribute', [tag, attribute]);
        }
    }

    /** An address found at `span`. */
    #found(line: number, span: Range, role: Role, named?: readonly [string, string]): void {
        const replaced = this.#replaced(span);
        // Variables that hold nothing leave no address to replace one with.
        const reference = replaced === '' ? this.#slice(span) : replaced;
        const resolved = resolve(this.#base ?? reference, reference);
        this.addresses.push(new Address(line, span, role, named, reference, resolved));
    }

    /**
     * What is written at `span`, its variables replaced, or as it is where one of them is not
     * defined.
     */
    #replaced(span: Range): string {
        const written = this.#slice(span);
        const replaced = substituted(written, this.#variables.variables, this.#budget);
        if ('text' in replaced) {
            return replaced.text;
        }
        if (replaced.unreplaced === 'expanded') {
            const most = this.#options.limits().mostExpanded();
            throw new PlaylistError('too_expanded', this.#bytes, span[0], most);
        }
        return written;
    }

    /**
     * The variable an `EXT-X-DEFINE` of `values` defines, where it defines one that no line before
     * it did.
     */
    #define(values: readonly Quoted[]): void {
        const get = (wanted: string): Range | undefined =>
            values.find(({ name }) => upper(this.#slice(name)) === wanted)?.inside;
        const [named, value] = [get('NAME'), get('VALUE')];
        const [imported, queried] = [get('IMPORT'), get('QUERYPARAM')];
        if (named !== undefined && value !== undefined) {
            this.#variables.define(this.#slice(named), this.#replaced(value));
        } else if (imported !== undefined) {
            const name = this.#slice(imported);
            this.#defined(name, this.#options.imported()?.get(name));
        } else if (queried !== undefined && this.#base !== undefined) {
            const name = this.#slice(queried);
            const query = queryParameter(this.#base, name);
            this.#defined(name, typeof query === 'string' ? undefined : query.value);
        }
    }

    /** Defines `name` as `value`, where it has one. */
    #defined(name: string, value: string | undefined): void {
        if (value !== undefined) {
            this.#variables.define(name, value);
        }
    }
}

/** Whether the attribute `name`, in capitals, holds an address, in whatever tag it stands. */
function isAddress(name: string): boolean {
    return name === 'URI' || name.endsWith('-URI') || name === 'X-ASSET-LIST';
}

/**
 * Every quoted value of an attribute in `bytes` from `start` up to `end`.
 *
 * A quote opens a value only after a name and its `=`. Any other is a character of what it stands in,
 * so that a stray one hides no address after it, and what a value holds is never read for another.
 */
function quotedIn(bytes: Uint8Array, start: number, end: number): Quoted[] {
    const list = bytes.subarray(0, end);
    const values: Quoted[] = [];
    let place = start;
    for (;;) {
        const open = list.indexOf(QUOTE, place);
        if (open === -1) {
            return values;
        }
        const name = namedBefore(list, place, open);
        if (name === undefined) {
            place = open + 1;
            continue;
        }
        const close = list.indexOf(QUOTE, open + 1);
        if (close === -1) {
            return values;
        }
        values.push({ name, inside: [open + 1, close] });
        place = close + 1;
    }
}

/** The name before the `=` that ends `list` at `end`, from `start` on, where there is one. */
function namedBefore(list: Uint8Array, start: number, end: number): Range | undefined {
    const equals = blankless(list, start, end) - 1;
    if (equals < start || list[equals] !== EQUALS) {
        return undefined;
    }
    const ended = blankless(list, start, equals);
    let named = ended;
    while (named > start && NAMING.has(Number(list[named - 1]))) {
        named -= 1;
    }
    return named === ended ? undefined : [named, ended];
}

/** Where `list` ends before `end`, without the spaces and the tabs there, from `start` on. */
function blankless(list: Uint8Array, start: number, end: number): number {
    let at = end;
    while (at > start && (list[at - 1] === SPACE || list[at - 1] === TAB)) {
        at -= 1;
    }
    return at;
}
