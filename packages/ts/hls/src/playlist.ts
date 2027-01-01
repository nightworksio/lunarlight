// A playlist as it was read: its tags, its addresses, the lines it skipped, and its variables.

import type { Range } from '@nightworksio/lunarlight-lines';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Limits } from './limits.ts';
import type { Value } from './value.ts';
import type { Variables } from './variables.ts';
import { rewritten } from './write.ts';

/**
 * Which of the two kinds of playlist it is (RFC 8216 §4.1), or that no line says which: a media
 * playlist, of segments and the tags that describe them; a multivariant playlist, which RFC 8216
 * calls a master playlist, of the variants and renditions a player chooses among; or `either`, a
 * playlist with no line only one kind may have, such as `#EXTM3U` alone or with `EXT-X-VERSION`
 * and `EXT-X-DEFINE`. That one is an empty playlist of either kind, and naming one would tell a
 * caller what no line says, so a caller that needs a kind decides. It may import variables, as a
 * media playlist may.
 */
export type PlaylistKind = 'media' | 'multivariant' | 'either';

/** Every kind of playlist, by the names the Rust crate gives them. */
export const PLAYLIST_KINDS: readonly PlaylistKind[] = ['media', 'multivariant', 'either'];

/**
 * What an address is in its playlist: a line of a media playlist, a media segment; the line after
 * an `EXT-X-STREAM-INF`, a variant's media playlist; or an attribute of a tag, which
 * {@link Address.tag} and {@link Address.attribute} name.
 */
export type Role = 'segment' | 'variant' | 'attribute';

/** Every role, by the names the Rust crate gives them. */
export const ROLES: readonly Role[] = ['segment', 'variant', 'attribute'];

/**
 * Why a line was not read as a tag or an address.
 *
 * - `blank`: the line is empty, or spaces alone. Blank lines are ignored (§4.1).
 * - `comment`: the line opens with `#` and not with `#EXT`, which a client ignores (§4.1).
 * - `tag_case`: the line opens with `#EXT` in another case, such as `#ext-x-key`. Tags are case
 *   sensitive, so it is a comment, and a player that reads it as a tag reads a playlist this
 *   reader did not.
 * - `unknown_tag`: the line is a tag this reader does not know, which a client ignores (§6.3.1 of
 *   the second edition). A newer client may know it, and fetch an address in it that is not among
 *   {@link Playlist.addresses}.
 * - `required_attribute`: the tag has an attribute starting with `REQ-` that it does not know,
 *   which makes a client ignore the whole tag (§6.3.1 of the second edition).
 * - `skipped_variant`: the line is the address of an `EXT-X-STREAM-INF` that was skipped, which a
 *   client ignores with it.
 * - `indented`: the line opens with spaces and then `#`. RFC 8216 allows no space before a tag, and
 *   an address opens with no `#`, so it is neither. A player that trims its lines reads it as a tag
 *   or a comment, and may fetch an address in it that is not among {@link Playlist.addresses}.
 */
export type Skip =
    | 'blank'
    | 'comment'
    | 'tag_case'
    | 'unknown_tag'
    | 'required_attribute'
    | 'skipped_variant'
    | 'indented';

/** Every reason a line is skipped, by the names the Rust crate gives them. */
export const SKIPS: readonly Skip[] = [
    'blank',
    'comment',
    'tag_case',
    'unknown_tag',
    'required_attribute',
    'skipped_variant',
    'indented',
];

/** One attribute of a tag: its name, and its value with its variables replaced. */
export class Attribute {
    readonly name: string;
    readonly value: Value;

    /** @internal */
    constructor(name: string, value: Value) {
        this.name = name;
        this.value = value;
    }
}

/**
 * One tag, as it was read.
 *
 * A value may be an address with a token in it, so its value is held in a private field, which
 * nothing that walks an object's properties reaches, and Node's inspector and its JSON show its
 * name, its line and its attributes' names, and no value.
 */
export class Tag {
    /** The line it is on, from 1. */
    readonly line: number;
    /** Where its line is in the bytes of the text, without its line end. */
    readonly span: Range;
    /** Its name, without the `#`: `EXT-X-KEY`. */
    readonly name: string;
    readonly #value: string | undefined;
    /** Its attributes, in the order they are written, where its value is an attribute list. */
    readonly attributes: readonly Attribute[];

    /** @internal */
    constructor(
        line: number,
        span: Range,
        name: string,
        value: string | undefined,
        attributes: readonly Attribute[],
    ) {
        this.line = line;
        this.span = span;
        this.name = name;
        this.#value = value;
        this.attributes = attributes;
    }

    /**
     * Its value, all that follows the first `:`, as it is written: `6.006,` for an `EXTINF`.
     * Nothing for a tag with no `:`.
     */
    get value(): string | undefined {
        return this.#value;
    }

    /** The value of its attribute `name`, matched exactly. */
    attribute(name: string): Value | undefined {
        return this.attributes.find((attribute) => attribute.name === name)?.value;
    }

    /** Its line, its name and its attributes' names. */
    toJSON(): { readonly line: number; readonly name: string; readonly attributes: string[] } {
        return {
            line: this.line,
            name: this.name,
            attributes: this.attributes.map((attribute) => attribute.name),
        };
    }
}

inspectedAs(Tag, 'Tag', (tag) => tag.toJSON());

/**
 * One address in a playlist: where it is, what it is, how it is written, and what it resolves to.
 *
 * It may carry a token, so what it says is held in private fields, which nothing that walks an
 * object's properties reaches, and Node's inspector and its JSON say where it is and what it is,
 * and never what it says.
 */
export class Address {
    /** The line it is on, from 1. */
    readonly line: number;
    /**
     * Where it is written in the bytes of the text: a line's address without the spaces around it,
     * an attribute's within its quotes, or, of one `readEvery` finds with no quotes around it, all
     * that is written. This is what {@link Playlist.rewrite} replaces.
     */
    readonly span: Range;
    /** What it is. */
    readonly role: Role;
    /** The tag it is an attribute of, or the whole value of, without the `#`. */
    readonly tag: string | undefined;
    /** The attribute it is the value of. */
    readonly attribute: string | undefined;
    /**
     * @internal Whether it is an attribute's value with no quotes of its own, which a new one is
     * written in the place of with them.
     */
    readonly unquoted: boolean;
    readonly #reference: string;
    readonly #resolved: string | undefined;

    /** @internal */
    constructor(
        line: number,
        span: Range,
        role: Role,
        named: readonly [tag: string, attribute: string | undefined] | undefined,
        reference: string,
        resolved: string | undefined,
        unquoted = false,
    ) {
        this.line = line;
        this.span = span;
        this.role = role;
        [this.tag, this.attribute] = named ?? [];
        this.unquoted = unquoted;
        this.#reference = reference;
        this.#resolved = resolved;
    }

    /** The address as the playlist names it, its variables replaced. */
    get reference(): string {
        return this.#reference;
    }

    /**
     * The address resolved against the playlist's own, as RFC 3986 §5.2 resolves it; or, where the
     * playlist was read without its address, the reference where it is absolute already. Nothing
     * for a relative reference with nothing to resolve it against.
     */
    get resolved(): string | undefined {
        return this.#resolved;
    }

    /** Its line, its role, and the tag and the attribute it is. */
    toJSON(): {
        readonly line: number;
        readonly role: Role;
        readonly tag: string | undefined;
        readonly attribute: string | undefined;
    } {
        return { line: this.line, role: this.role, tag: this.tag, attribute: this.attribute };
    }
}

inspectedAs(Address, 'Address', (address) => address.toJSON());

/** A line that was skipped, and why. */
export class Skipped {
    /** The line, from 1. */
    readonly line: number;
    /** Where the line is in the bytes of the text, without its line end. */
    readonly span: Range;
    /** Why it was skipped. */
    readonly reason: Skip;

    /** @internal */
    constructor(line: number, span: Range, reason: Skip) {
        this.line = line;
        this.span = span;
        this.reason = reason;
    }
}

/**
 * A playlist read within its limits.
 *
 * It keeps the bytes it was read from, so that {@link Playlist.rewrite} can give that text back with
 * its addresses changed and every other byte as it was.
 *
 * Its addresses may carry tokens, so its text is held in a private field, which nothing that walks
 * an object's properties reaches, and Node's inspector and its JSON say what kind it is and how
 * many of each thing it holds, and nothing of what they say.
 */
export class Playlist {
    readonly #text: string;
    /** Which kind of playlist it is. */
    readonly kind: PlaylistKind;
    /** The version its `EXT-X-VERSION` names, if it has one. */
    readonly version: bigint | undefined;
    /**
     * Every tag read, `EXTM3U` first, in the order they are written. A tag that was skipped is not
     * among them.
     */
    readonly tags: readonly Tag[];
    /**
     * Every address, in the order they are written: each line that is one, and each attribute of a
     * tag that is one.
     */
    readonly addresses: readonly Address[];
    /** Every line that was not read as a tag or an address, with why. */
    readonly skipped: readonly Skipped[];
    /**
     * The variables its `EXT-X-DEFINE` tags defined. A media playlist of this one, if it is a
     * multivariant playlist, imports from these.
     */
    readonly variables: Variables;
    readonly #bytes: Uint8Array;
    readonly #limits: Limits;

    /** @internal */
    constructor(
        read: {
            readonly text: string;
            readonly kind: PlaylistKind;
            readonly version: bigint | undefined;
            readonly tags: readonly Tag[];
            readonly addresses: readonly Address[];
            readonly skipped: readonly Skipped[];
            readonly variables: Variables;
        },
        bytes: Uint8Array,
        limits: Limits,
    ) {
        this.#text = read.text;
        this.kind = read.kind;
        this.version = read.version;
        this.tags = read.tags;
        this.addresses = read.addresses;
        this.skipped = read.skipped;
        this.variables = read.variables;
        this.#bytes = bytes;
        this.#limits = limits;
    }

    /** The text it was read from. */
    get text(): string {
        return this.#text;
    }

    /**
     * The text with each address `replace` gives a new one for written as that, and every other
     * byte as it was read. An address it gives nothing for is kept as it is written, its variables
     * unreplaced.
     *
     * A new address is written as it is given, so a relative one is read against wherever the
     * player fetches the rewritten playlist from. A variable the playlist defines from its own
     * address, with `QUERYPARAM`, is read by the player from the address it fetches the rewritten
     * playlist from.
     *
     * @throws {PlaylistError} `bad_replacement` where a new address would not read back as itself,
     * and `too_large` where the text written would be longer than the limits it was read within,
     * each at the address it is about
     */
    rewrite(replace: (address: Address) => string | undefined): string {
        return rewritten(this.#bytes, this.addresses, this.#limits.mostBytes(), replace);
    }

    /** Its kind, its version, and how many tags, addresses, skipped lines and variables it has. */
    toJSON(): {
        readonly kind: PlaylistKind;
        readonly version: string | undefined;
        readonly tags: number;
        readonly addresses: number;
        readonly skipped: number;
        readonly variables: number;
    } {
        return {
            kind: this.kind,
            version: this.version?.toString(),
            tags: this.tags.length,
            addresses: this.addresses.length,
            skipped: this.skipped.length,
            variables: this.variables.size,
        };
    }
}

inspectedAs(Playlist, 'Playlist', (playlist) => playlist.toJSON());
