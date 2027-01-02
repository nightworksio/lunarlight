// A playlist read, line by line, within its limits.

import {
    cut,
    isControl,
    lossy,
    textOf,
    upper,
    utf8,
    validUpTo,
} from '@nightworksio/lunarlight-shared';
import { resolve, split as parts } from '@nightworksio/lunarlight-http';
import { type Range, linesIn } from '@nightworksio/lunarlight-lines';

import { type Pair, pairsIn } from './attributes.ts';
import { type Kind, PlaylistError } from './error.ts';
import type { Limits } from './limits.ts';
import { Options } from './options.ts';
import {
    Address,
    Attribute,
    Playlist,
    type PlaylistKind,
    type Role,
    type Skip,
    Skipped,
    Tag,
} from './playlist.ts';
import { type Group, type Known, addressesOf, known, knowsRequired } from './tags.ts';
import { Value, float, integer } from './value.ts';
import { type Growing, Variables, isName, queryParameter, substituted } from './variables.ts';

/** What the first line of every playlist is (RFC 8216 §4.3.1.1). */
const HEADER = '#EXTM3U';

/** The tag a variant is, whose address is the line after it. */
export const VARIANT = 'EXT-X-STREAM-INF';

/** The tag a variable is defined with. */
export const DEFINE = 'EXT-X-DEFINE';

/** The attributes of `EXT-X-DEFINE` that name its variable. They are names, which no reference is replaced in. */
const NAMING = ['NAME', 'IMPORT', 'QUERYPARAM'];

const NEWLINE = 0x0a;
const RETURN = 0x0d;
const SPACE = 0x20;
const HASH = 0x23;
const COLON = 0x3a;
/** The first byte of every character from U+0080 to U+00BF. */
const LATIN = 0xc2;

/**
 * The byte of `bytes`, which are UTF-8, that the first control character other than a line end
 * starts at, or -1 where there is none. A line end is a line feed, or a carriage return before one
 * (RFC 8216 §4.1); a tab is a control.
 *
 * A character below U+0080 is the one byte of its own value, and one from U+0080 to U+00BF, the
 * controls of C1 among them, is 0xC2 and then the byte of its own value, so no other byte starts a
 * control, and the text is not walked a character at a time.
 */
function controlAt(bytes: Uint8Array): number {
    return bytes.findIndex((byte, at) => {
        const next = bytes[at + 1];
        if (byte === RETURN) {
            return next !== NEWLINE;
        }
        if (byte === LATIN) {
            return isControl(Number(next));
        }
        return byte < 0x80 && byte !== NEWLINE && isControl(byte);
    });
}

/**
 * The text of `bytes`, within the bytes `limits` allow.
 *
 * @throws {PlaylistError} where there are more, or they are not UTF-8
 */
export function decoded(bytes: Uint8Array, limits: Limits): string {
    const most = limits.mostBytes();
    if (bytes.length > most) {
        throw new PlaylistError('too_large', bytes, most, most);
    }
    const text = textOf(bytes);
    if (text === undefined) {
        throw new PlaylistError('encoding', bytes, validUpTo(bytes));
    }
    return text;
}

/**
 * The address `bytes` were fetched from, where `options` have one.
 *
 * @throws {PlaylistError} where nothing can be resolved against it
 */
function based(options: Options, bytes: Uint8Array): string | undefined {
    const base = options.address()?.expose();
    if (base !== undefined && parts(base).scheme === undefined) {
        throw new PlaylistError('relative_base', bytes, 0);
    }
    return base;
}

/**
 * The text of `bytes`, before a line of it is read: within the limits' bytes, UTF-8 with no byte
 * order mark, and no control character but where a line may hold one.
 *
 * @throws {PlaylistError} where it is not, as its kind says
 */
function opened(bytes: Uint8Array, limits: Limits): string {
    const text = decoded(bytes, limits);
    if (text.startsWith('\uFEFF')) {
        throw new PlaylistError('byte_order_mark', bytes, 0);
    }
    const control = controlAt(bytes);
    if (control >= 0) {
        throw new PlaylistError('control_character', bytes, control);
    }
    return text;
}

/**
 * `playlist` read as an HLS playlist, of either kind, within `options`: its bytes, or a text, which
 * is read as its UTF-8.
 *
 * Every line is a tag, an address, or skipped with its reason. Each address is found, its variables
 * replaced, and resolved against the options' address. Nothing is fetched: an `IMPORT` reads the
 * variables the options hand over.
 *
 * @throws {PlaylistError} where the text passes a limit, is not a playlist as RFC 8216 §4 writes
 * one, or names a variable it cannot have, as its kind says
 */
export function read(playlist: Uint8Array | string, options: Options = new Options()): Playlist {
    const bytes = typeof playlist === 'string' ? utf8(playlist) : playlist;
    const limits = options.limits();
    const text = opened(bytes, limits);
    const reader = new Reader(bytes, options);
    // The lines are walked in the bytes held, so that a text given as a string is encoded once.
    for (const line of linesIn(bytes, 'newline')) {
        // The empty line after the last line end is no line of the playlist: RFC 8216 ends lines,
        // it does not part them.
        if (line.number > 1 && line.whole[0] === line.whole[1]) {
            break;
        }
        if (line.number > limits.mostLines()) {
            throw new PlaylistError('too_many_lines', bytes, line.whole[0], limits.mostLines());
        }
        if (line.number === 1 && reader.slice(line.content) !== HEADER) {
            throw new PlaylistError('not_a_playlist', bytes, 0);
        }
        reader.line(line.number, line.content);
    }
    return reader.finish(text, limits);
}

/** An `EXT-X-STREAM-INF` whose address has not come yet: where it is, and whether it was skipped. */
interface Variant {
    readonly at: number;
    readonly skipped: boolean;
}

/** What every reader of a text holds: its bytes, what it is read with, and its variables so far. */
export class Reading {
    protected readonly bytes: Uint8Array;
    protected readonly options: Options;
    /** The address the text was fetched from, where there is one. */
    protected readonly base: string | undefined;
    /** The bytes references may still add. */
    protected readonly budget: { left: number };
    protected readonly variables: Growing = Variables.growing();

    constructor(bytes: Uint8Array, options: Options) {
        this.bytes = bytes;
        this.options = options;
        this.base = based(options, bytes);
        this.budget = { left: options.limits().mostExpanded() };
    }

    /** The text of the bytes in `range`, which starts and ends beside ASCII. */
    slice([start, end]: Range): string {
        return lossy(this.bytes.subarray(start, end));
    }
}

/** What a reader holds between one line and the next. */
class Reader extends Reading {
    readonly #tags: Tag[] = [];
    readonly #addresses: Address[] = [];
    readonly #skipped: Skipped[] = [];
    /** The tags read that may appear once. */
    readonly #once = new Set<string>();
    #version: bigint | undefined;
    /** Whether a line made it a media playlist. */
    #media = false;
    /** Whether a line made it a multivariant playlist. */
    #multivariant = false;
    #variant: Variant | undefined;
    /** Where the first `IMPORT` is. */
    #import: number | undefined;

    #error(kind: Kind, at: number, limit?: number): PlaylistError {
        return new PlaylistError(kind, this.bytes, at, limit);
    }

    #skip(line: number, span: Range, reason: Skip): void {
        this.#skipped.push(new Skipped(line, span, reason));
    }

    /** One line, as its content `span` holds it. */
    line(line: number, span: Range): void {
        const content = this.bytes.subarray(...span);
        const first = content.find((byte) => byte !== SPACE);
        if (first === undefined) {
            this.#skip(line, span, 'blank');
        } else if (content[0] === HASH) {
            this.#hashed(line, span, content);
        } else if (first === HASH) {
            // Neither a tag nor an address: a player that trims the line reads a tag or a comment
            // where one that does not reads an address, so it is skipped with a reason a caller
            // can refuse.
            this.#skip(line, span, 'indented');
        } else {
            this.#addressLine(line, span, content);
        }
    }

    /** A line that opens with `#`: a tag, or a comment. */
    #hashed(line: number, span: Range, content: Uint8Array): void {
        const colon = content.indexOf(COLON);
        const [start, end] = span;
        const named = colon === -1 ? end : start + colon;
        const name = this.slice([start + 1, named]);
        const tag = known(name);
        if (tag !== undefined) {
            this.#tag(line, span, tag, colon === -1 ? undefined : named + 1);
            return;
        }
        let reason: Skip = 'comment';
        if (known(upper(name)) !== undefined) {
            reason = 'tag_case';
        } else if (name.startsWith('EXT')) {
            reason = 'unknown_tag';
        }
        this.#skip(line, span, reason);
    }

    /** A line that is an address. */
    #addressLine(line: number, span: Range, content: Uint8Array): void {
        // RFC 8216 allows no space around an address, and an address holds none, so the spaces
        // around one are read off it: what is left is what any reader takes it to be.
        const start = span[0] + content.findIndex((byte) => byte !== SPACE);
        const end = span[0] + content.findLastIndex((byte) => byte !== SPACE) + 1;
        const variant = this.#variant;
        this.#variant = undefined;
        if (variant?.skipped === true) {
            this.#skip(line, span, 'skipped_variant');
            return;
        }
        let role: Role = 'variant';
        if (variant === undefined) {
            this.#group('media', span[0]);
            role = 'segment';
        }
        const reference = this.#substituted(this.slice([start, end]), start);
        this.#found(line, [start, end], role, undefined, reference);
    }

    /** An address found at `span`, as `reference` names it. */
    #found(
        line: number,
        span: Range,
        role: Role,
        named: readonly [string, string] | undefined,
        reference: string,
    ): void {
        if (reference === '') {
            throw this.#error('empty_address', span[0]);
        }
        // Without a base, an absolute reference is its own: resolving it against itself takes its
        // dot segments out as any base would.
        const resolved = resolve(this.base ?? reference, reference);
        this.#addresses.push(new Address(line, span, role, named, reference, resolved));
    }

    /** `text`, at byte `at`, with its references replaced. */
    #substituted(text: string, at: number): string {
        const replaced = substituted(text, this.variables.variables, this.budget);
        if ('text' in replaced) {
            return replaced.text;
        }
        const { unreplaced } = replaced;
        if (unreplaced === 'expanded') {
            throw this.#error('too_expanded', at, this.options.limits().mostExpanded());
        }
        throw this.#error('undefined_variable', at + unreplaced);
    }

    /** A line of a tag of `group` at `at`, which may make the playlist one of both kinds. */
    #group(group: Group, at: number): void {
        if (group === 'either') {
            return;
        }
        const media = group === 'media';
        if (media ? this.#multivariant : this.#media) {
            throw this.#error('mixed_kinds', at);
        }
        this.#media ||= media;
        this.#multivariant ||= !media;
    }

    /** A tag this reader knows, whose value, where it has one, starts at `valued`. */
    #tag(line: number, span: Range, tag: Known, valued: number | undefined): void {
        const [at, end] = span;
        const value = valued === undefined ? undefined : this.slice([valued, end]);
        const pairs = this.#pairs(tag, at, valued, end, value);
        const names = this.#names(pairs);
        if ([...names].some((name) => name.startsWith('REQ-') && !knowsRequired(tag.name, name))) {
            if (tag.name === VARIANT) {
                this.#openVariant(at, true);
            }
            this.#skip(line, span, 'required_attribute');
            return;
        }
        if (tag.once && this.#once.has(tag.name)) {
            throw this.#error('repeated_tag', at);
        }
        this.#once.add(tag.name);
        this.#group(tag.group, at);
        if (tag.name === 'EXT-X-VERSION') {
            this.#version = integer(value);
        }
        const read = pairs.map((pair) => [pair, this.#attribute(tag, pair)] as const);
        const attributes = read.map(([, attribute]) => attribute);
        const classed = attributes.find((attribute) => attribute.name === 'CLASS')?.value;
        const addressed = addressesOf(tag, classed?.asQuoted());
        for (const [pair, attribute] of read) {
            if (addressed.includes(attribute.name)) {
                this.#addressed(line, tag, pair, attribute);
            }
        }
        if (tag.name === DEFINE) {
            this.#define(attributes, at);
        }
        if (tag.name === VARIANT) {
            this.#openVariant(at, false);
        }
        this.#tags.push(new Tag(line, span, tag.name, value, attributes));
    }

    /**
     * The names of `pairs`, each once.
     *
     * @throws {PlaylistError} where a name is repeated
     */
    #names(pairs: readonly Pair[]): Set<string> {
        const names = new Set<string>();
        for (const pair of pairs) {
            const name = this.slice(pair.name);
            if (names.has(name)) {
                throw this.#error('repeated_attribute', pair.name[0]);
            }
            names.add(name);
        }
        return names;
    }

    /**
     * The address that `attribute` of `tag` on `line` holds, found and kept.
     *
     * @throws {PlaylistError} where it is not quoted
     */
    #addressed(line: number, tag: Known, pair: Pair, attribute: Attribute): void {
        const reference = attribute.value.asQuoted();
        if (reference === undefined) {
            throw this.#error('unquoted_address', pair.value[0]);
        }
        const inside: Range = [pair.value[0] + 1, pair.value[1] - 1];
        this.#found(line, inside, 'attribute', [tag.name, attribute.name], reference);
    }

    /**
     * The pairs of a tag at `at` whose value is `value`, from `valued` up to `end`: none where it
     * is not an attribute list and its value is in its form.
     */
    #pairs(
        tag: Known,
        at: number,
        valued: number | undefined,
        end: number,
        value: string | undefined,
    ): Pair[] {
        if (tag.form === 'attributes' && valued !== undefined) {
            const pairs = pairsIn(this.bytes, valued, end);
            if (typeof pairs === 'number') {
                throw this.#error('bad_attributes', pairs);
            }
            return pairs;
        }
        if (!formed(tag, value)) {
            throw this.#error('bad_tag', at);
        }
        return [];
    }

    /**
     * The attribute of a tag that `pair` writes, its quoted string or hexadecimal sequence with its
     * references replaced (§4.3 of the second edition).
     */
    #attribute(tag: Known, pair: Pair): Attribute {
        const name = this.slice(pair.name);
        const written = this.slice(pair.value);
        const naming = tag.name === DEFINE && NAMING.includes(name);
        let value = new Value(written, false);
        if (pair.quoted) {
            const inside = written.slice(1, -1);
            const at = pair.value[0] + 1;
            value = new Value(naming ? inside : this.#substituted(inside, at), true);
        } else if (/^0[xX]/u.test(written)) {
            value = new Value(this.#substituted(written, pair.value[0]), false);
        }
        return new Attribute(name, value);
    }

    /** The variable an `EXT-X-DEFINE` at `at` defines (§4.4.2.3 of the second edition). */
    #define(attributes: readonly Attribute[], at: number): void {
        const get = (name: string): Value | undefined =>
            attributes.find((attribute) => attribute.name === name)?.value;
        const [first, second] = NAMING.flatMap((how) => {
            const named = get(how);
            return named === undefined ? [] : [[how, named] as const];
        });
        if (first === undefined || second !== undefined) {
            throw this.#error('bad_define', at);
        }
        const [how, named] = first;
        const name = named.asQuoted();
        const given = get('VALUE');
        if (name === undefined || !isName(name) || (given !== undefined) !== (how === 'NAME')) {
            throw this.#error('bad_define', at);
        }
        let value: string | undefined;
        if (how === 'NAME') {
            value = given?.asQuoted();
            if (value === undefined) {
                throw this.#error('bad_define', at);
            }
        } else if (how === 'IMPORT') {
            this.#import ??= at;
            value = this.options.imported()?.get(name);
            if (value === undefined) {
                throw this.#error('unimported_variable', at);
            }
        } else {
            value = this.#queried(name, at);
        }
        if (!this.variables.define(name, value)) {
            throw this.#error('repeated_variable', at);
        }
    }

    /** The value of the variable `name` a `QUERYPARAM` at `at` defines from the playlist's address. */
    #queried(name: string, at: number): string {
        const queried = this.base === undefined ? 'missing' : queryParameter(this.base, name);
        if (queried === 'missing') {
            throw this.#error('missing_query_parameter', at);
        }
        if (queried === 'bad') {
            throw this.#error('bad_query_parameter', at);
        }
        return queried.value;
    }

    /**
     * An `EXT-X-STREAM-INF` at `at`, whose address is the next line that is one. One before it whose
     * address has not come has none.
     */
    #openVariant(at: number, skipped: boolean): void {
        const open = this.#variant;
        this.#variant = { at, skipped };
        if (open?.skipped === false) {
            throw this.#error('variant_without_address', open.at);
        }
    }

    /** Which kind the lines read make it, where any does. */
    #kind(): PlaylistKind {
        if (this.#media) {
            return 'media';
        }
        return this.#multivariant ? 'multivariant' : 'either';
    }

    /** The playlist of `text`, once every line is read. */
    finish(text: string, limits: Limits): Playlist {
        if (this.#variant?.skipped === false) {
            throw this.#error('variant_without_address', this.#variant.at);
        }
        if (this.#import !== undefined && this.#multivariant) {
            throw this.#error('bad_define', this.#import);
        }
        return new Playlist(
            {
                text,
                kind: this.#kind(),
                version: this.#version,
                tags: this.#tags,
                addresses: this.#addresses,
                skipped: this.#skipped,
                variables: this.variables.variables,
            },
            this.bytes,
            limits,
        );
    }
}

/** Whether a tag of `tag`'s form, but for an attribute list, may have `value`. */
function formed(tag: Known, value: string | undefined): boolean {
    // A tag with no `:` is bare, and one of any other form has a value.
    if (value === undefined) {
        return tag.form === 'bare';
    }
    switch (tag.form) {
        case 'integer':
            return integer(value) !== undefined;
        case 'enumerated':
            return Value.of(value)?.isQuoted === false;
        case 'inf':
            return float(cut(value, ',')?.[0]) !== undefined;
        case 'byte_range': {
            const [length, offset] = cut(value, '@') ?? [value];
            return (
                integer(length) !== undefined &&
                (offset === undefined || integer(offset) !== undefined)
            );
        }
        case 'text':
            return value !== '';
        default:
            return false;
    }
}
