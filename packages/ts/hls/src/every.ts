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
// - in each line that opens with `#EXT` in any case, a tag known or not, each value of an attribute
//   named `URI`, in any case, or with a name that ends in `-URI`, as `SERVER-URI` and `X-ASSET-URI`
//   do, and of `X-ASSET-LIST`, in quotes or not;
// - the whole value of a tag whose name ends in `PREFETCH`, as `EXT-X-PREFETCH` names the segment to
//   come, and of any other that opens with a scheme and `://`.
//
// So it finds every address `read` finds in a playlist it reads, and others beside them.
//
// A value with no quotes, or whose quote nothing closes, runs to the next comma or the end of its
// line, whatever it holds, a quote or a space among them: a player that ends it sooner reads a part
// of what is replaced, and never what is left. A new address is written there in quotes, and one
// that is kept is left as it is.
//
// What a player would have to read otherwise than any of these is not found: an address in a comment,
// in the title of an `EXTINF`, or in an attribute of another name, such as the `tvg-logo` and
// `url-tvg` of a list of channels.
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
const COMMA = 0x2c;
const COLON = 0x3a;

/** The attributes an `EXT-X-DEFINE` defines a variable with. */
const DEFINING = ['NAME', 'VALUE', 'IMPORT', 'QUERYPARAM'];

/** What the whole value of a tag opens with where it is the address of a host. */
const SCHEME = /^[A-Za-z][A-Za-z0-9+.-]*:\/\//u;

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
     * Every address, in the order they are written. One in a tag names it, and the attribute it is
     * the value of, in capitals.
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
 * within `options`: each line that is no tag and no comment, and each `URI` of a tag, known or not, in
 * quotes or not.
 *
 * A variable is replaced where the text defines it on an earlier line, as `read` replaces one, and an
 * address that refers to one it does not define, or whose variables hold nothing, is given as it is
 * written. The role of a line is `variant` where it is the first after an `EXT-X-STREAM-INF`. The
 * whole value of a tag is of the role `attribute`, and names its tag and no attribute.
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

/** What an address, or the value of an attribute, is written as. */
interface Written {
    /** What a new address takes the place of. */
    readonly span: Range;
    /** What it says, without the quote nothing closes that it may open with. */
    readonly inside: Range;
    /** Whether it is an attribute's, with no quotes around it. */
    readonly unquoted: boolean;
}

/** What is written at `span`, and nothing around it. */
function whole(span: Range): Written {
    return { span, inside: span, unquoted: false };
}

/** The value of an attribute, and the attribute's name in capitals. */
interface Valued extends Written {
    readonly name: string;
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
            this.#found(line, role, whole([start, end]));
        } else if (upper(written.slice(0, 4)) === '#EXT') {
            this.#tag(line, [start, end], written);
        }
    }

    /** The tag at `span`, which is `written`, and whose first character is its `#`. */
    #tag(line: number, span: Range, written: string): void {
        const length = written.search(/[: \t]/u);
        const named = length === -1 ? written : written.slice(0, length);
        const tag = upper(named.slice(1));
        if (tag === VARIANT) {
            this.#variant = true;
        }
        const defines = tag === DEFINE;
        const list = span[0] + byteLength(named);
        const values = valuesIn(
            this.#bytes.subarray(0, span[1]),
            list,
            (name) => isAddress(name) || (defines && DEFINING.includes(name)),
        );
        if (defines) {
            this.#define(values);
        }
        const addresses = values.filter(
            ({ name, inside }) => isAddress(name) && inside[0] < inside[1],
        );
        const value = this.#valueFrom(list, span[1]);
        const ahead = tag.endsWith('PREFETCH') && addresses.length === 0;
        if (value[0] < value[1] && (ahead || SCHEME.test(this.#slice(value)))) {
            this.#found(line, 'attribute', whole(value), [tag, undefined]);
            return;
        }
        for (const [at, address] of addresses.entries()) {
            if (at > 0) {
                this.#beside += 1;
                this.counted(line, address.inside[0]);
            }
            this.#found(line, 'attribute', address, [tag, address.name]);
        }
    }

    /** Where the whole value of a tag is, whose name ends at `start` and which ends at `end`. */
    #valueFrom(start: number, end: number): Range {
        const after = blanksPast(this.#bytes, start, end);
        const colon = after < end && this.#bytes[after] === COLON;
        return [colon ? blanksPast(this.#bytes, after + 1, end) : after, end];
    }

    /** Keeps the address `written`, of `role`, in the tag and the attribute of `named`. */
    #found(
        line: number,
        role: Role,
        written: Written,
        named?: readonly [string, string | undefined],
    ): void {
        const { span, inside, unquoted } = written;
        const replaced = this.#replaced(inside);
        // Variables that hold nothing leave no address to replace one with.
        const reference = replaced === '' ? this.#slice(inside) : replaced;
        const resolved = resolve(this.#base ?? reference, reference);
        this.addresses.push(new Address(line, span, role, named, reference, resolved, unquoted));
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
    #define(values: readonly Valued[]): void {
        const get = (wanted: string): Range | undefined =>
            values.find(({ name }) => name === wanted)?.inside;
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
 * The value of every attribute in `list` from `start` on whose name, in capitals, `takes` says is asked
 * for.
 *
 * What a quoted value holds is never read for another attribute, whatever the name of its own. What a
 * value with no quotes holds is, where its name is not asked for, since only who knows that attribute
 * knows where it ends.
 */
function valuesIn(list: Uint8Array, start: number, takes: (name: string) => boolean): Valued[] {
    const values: Valued[] = [];
    let place = start;
    for (;;) {
        const equals = list.indexOf(EQUALS, place);
        if (equals === -1) {
            return values;
        }
        const named = nameBefore(list, place, equals);
        const name = upper(lossy(list.subarray(...named)));
        const opens = blanksPast(list, equals + 1, list.length);
        const quoted = list[opens] === QUOTE;
        const inside = quoted ? opens + 1 : opens;
        const close = quoted && name !== '' ? closing(list, inside) : undefined;
        if (close !== undefined) {
            if (takes(name)) {
                values.push({ name, ...whole([inside, close]) });
            }
            place = close + 1;
        } else if (takes(name) && isParted(list, place, named[0])) {
            const comma = list.indexOf(COMMA, opens);
            place = comma === -1 ? list.length : comma;
            const ends = blankless(list, opens, place);
            values.push({
                name,
                span: [opens, ends],
                inside: [Math.min(inside, ends), ends],
                unquoted: true,
            });
        } else {
            place = equals + 1;
        }
    }
}

/**
 * Where the attribute's name right before the `=` at `equals` is, from `start` on, which is nowhere
 * where there is none.
 */
function nameBefore(list: Uint8Array, start: number, equals: number): Range {
    const ended = blankless(list, start, equals);
    let named = ended;
    while (named > start && NAMING.has(Number(list[named - 1]))) {
        named -= 1;
    }
    return [named, ended];
}

/**
 * Whether a name that starts at `start` is parted from what is before it, or follows right after the
 * quoted value that ended at `place`. A `uri=` in the query of an address is no attribute.
 */
function isParted(list: Uint8Array, place: number, start: number): boolean {
    const before = list[start - 1];
    return (
        before === COMMA ||
        before === COLON ||
        isBlank(before) ||
        (start === place && before === QUOTE)
    );
}

/**
 * The quote that closes the value whose first byte is at `inside`, or nothing where none does: where
 * there is none, and where the next one opens the value of another attribute, as in
 * `URI="a,NAME="b"`.
 */
function closing(list: Uint8Array, inside: number): number | undefined {
    const close = list.indexOf(QUOTE, inside);
    if (close === -1) {
        return undefined;
    }
    const next = list[close + 1];
    const ended = next === undefined || next === COMMA || isBlank(next);
    const held = blankless(list, inside, close);
    return ended || held === inside || list[held - 1] !== EQUALS ? close : undefined;
}

/** Whether `byte` may stand between an attribute's name, its `=` and its value. */
function isBlank(byte: number | undefined): boolean {
    return byte === SPACE || byte === TAB;
}

/** Where `list` goes on after the spaces and the tabs at `start`, up to `end`. */
function blanksPast(list: Uint8Array, start: number, end: number): number {
    let at = start;
    while (at < end && isBlank(list[at])) {
        at += 1;
    }
    return at;
}

/** Where `list` ends before `end`, without the spaces and the tabs there, from `start` on. */
function blankless(list: Uint8Array, start: number, end: number): number {
    let at = end;
    while (at > start && isBlank(list[at - 1])) {
        at -= 1;
    }
    return at;
}
