// A page as it was measured and shot, and what the measuring function wrote read within every
// bound, as the Rust crate's `page` module does.

import { fromBase64 } from '@nightworksio/lunarlight-encoding';

import type { Reason } from './error.ts';
import { type Limits, type Node, asString, member, read, written } from './frame.ts';
import { type Address, MOST_COORDINATE, MOST_SIDE, type Rect, isName } from './plan.ts';

/** The eight bytes every PNG begins with. */
export const SIGNATURE: readonly number[] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

/** Why a marked element was not shot: it is nothing wide or high, or nothing of it is on the page. */
export type Skipped = 'zero_size' | 'off_page';

/** Every reason an element is not shot for, in the order Rust lists them. */
export const SKIPPED: readonly Skipped[] = ['zero_size', 'off_page'];

/** One marked element of a page. */
export interface Element {
    /** The value of its marker. */
    readonly name: string;
    /** Where it is: the part of it that was shot, or all of it as the page said where none was. */
    readonly rect: Rect;
    /** Why it was not shot, where it was not. */
    readonly skipped: Skipped | undefined;
    /** Its PNG, where it was shot. */
    readonly png: Uint8Array | undefined;
}

/** One page as it was shot: the whole of it, and each marked element. */
export interface Page {
    /** Its number in the plan, from 0. */
    readonly index: number;
    readonly url: Address;
    /** The width of its capture, in CSS pixels. */
    readonly width: number;
    /** The height of its capture, in CSS pixels. */
    readonly height: number;
    /** Whether the page is larger than its capture, which holds its top left. */
    readonly truncated: boolean;
    /** The PNG of the whole page. */
    readonly png: Uint8Array;
    readonly elements: readonly Element[];
}

/** A reason a page fails for, as what is thrown while it is read. */
class Unread extends Error {
    readonly reason: Reason;

    constructor(reason: Reason) {
        super(reason);
        this.reason = reason;
    }
}

/**
 * The PNG `text` writes in base64, where it writes one: padded base64 as both protocols write a
 * capture, of bytes that begin as a PNG does.
 */
export function png(text: string): Uint8Array | undefined {
    const bytes = fromBase64(text);
    return bytes !== undefined && SIGNATURE.every((byte, at) => bytes[at] === byte)
        ? bytes
        : undefined;
}

/**
 * A whole number as the measuring function writes one: digits, after a `-` where `signed`. Or the
 * reason it is refused for: `bad_measure` where it is written any other way, and `bad_rect` where
 * it is further out than a page reaches.
 */
function whole(node: Node | undefined, signed: boolean): number | 'bad_measure' | 'bad_rect' {
    const said = written(node);
    if (said === undefined || !(signed ? /^-?\d+$/ : /^\d+$/).test(said)) {
        return 'bad_measure';
    }
    const value = Number(said);
    if (Math.abs(value) > MOST_COORDINATE) {
        return 'bad_rect';
    }
    // `-0` is nothing, as it is in Rust's integers.
    return value === 0 ? 0 : value;
}

/** The member `key` of `root` as a size: a whole number, not below nothing. */
function size(root: Node, key: string): number {
    const read = whole(member(root, key), false);
    if (typeof read !== 'number') {
        throw new Unread(read);
    }
    return read;
}

/** The side of a capture of a page `side` CSS pixels long: all of it, up to {@link MOST_SIDE}. */
function captured(side: number): number {
    return Math.min(side, MOST_SIDE);
}

/** One element as the measuring function wrote it, on a captured page `width` by `height`. */
function element(item: Node, width: number, height: number): Element {
    const parts = item.kind === 'array' ? item.children : [];
    const name = asString(parts[0]);
    if (parts.length !== 5 || name === undefined) {
        throw new Unread('bad_measure');
    }
    // How each part is written is judged first, then the name, then how far out each number is.
    const [x, y, wide, high] = [true, true, false, false].map((signed, at) =>
        whole(parts[at + 1], signed),
    );
    if ([x, y, wide, high].includes('bad_measure')) {
        throw new Unread('bad_measure');
    }
    if (!isName(name)) {
        throw new Unread('bad_name');
    }
    if (
        typeof x !== 'number' ||
        typeof y !== 'number' ||
        typeof wide !== 'number' ||
        typeof high !== 'number'
    ) {
        throw new Unread('bad_rect');
    }
    const said: Rect = { x, y, width: wide, height: high };
    if (wide === 0 || high === 0) {
        return { name, rect: said, skipped: 'zero_size', png: undefined };
    }
    const [left, top] = [Math.max(x, 0), Math.max(y, 0)];
    const [right, bottom] = [Math.min(x + wide, width), Math.min(y + high, height)];
    if (right <= left || bottom <= top) {
        return { name, rect: said, skipped: 'off_page', png: undefined };
    }
    const rect: Rect = { x: left, y: top, width: right - left, height: bottom - top };
    return { name, rect, skipped: undefined, png: undefined };
}

/**
 * The page numbered `index` at `url`, as `text` measures it: what the measuring function wrote,
 * read within `limits`, with `most` elements at most. Nothing is shot yet.
 *
 * Nothing the page wrote is taken as it is. Its size is a whole number of pixels above nothing; each
 * element is a name and four whole numbers; each name is one {@link isName} takes and no other
 * element's; and no number is further out than {@link MOST_COORDINATE}. An element nothing wide or
 * high, or with nothing of it on the captured page, is kept and not shot. Any other is cut to the
 * part of it that is on the page.
 *
 * It answers the reason the page fails for where it breaks one of those.
 */
export function measured(
    index: number,
    url: Address,
    text: string,
    most: number,
    limits: Limits,
): Page | Reason {
    try {
        return page(index, url, text, most, limits);
    } catch (error) {
        // Nothing else is thrown: every refusal of what a page wrote is an `Unread`.
        return (error as Unread).reason;
    }
}

/** {@link measured}, which throws the reason as an {@link Unread}. */
function page(index: number, url: Address, text: string, most: number, limits: Limits): Page {
    let root: Node;
    try {
        root = read(text, limits);
    } catch {
        throw new Unread('bad_measure');
    }
    const wide = size(root, 'width');
    const high = size(root, 'height');
    const listed = member(root, 'elements');
    if (wide === 0 || high === 0 || listed?.kind !== 'array') {
        throw new Unread('bad_measure');
    }
    if (listed.children.length > most) {
        throw new Unread('too_many');
    }
    const [width, height] = [captured(wide), captured(high)];
    const elements: Element[] = [];
    for (const item of listed.children) {
        const read = element(item, width, height);
        if (elements.some((seen) => seen.name === read.name)) {
            throw new Unread('duplicate_name');
        }
        elements.push(read);
    }
    const truncated = wide > MOST_SIDE || high > MOST_SIDE;
    return { index, url, width, height, truncated, png: new Uint8Array(), elements };
}
