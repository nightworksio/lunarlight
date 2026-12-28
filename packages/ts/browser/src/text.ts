// The texts of a page that carry a name, as the Rust crate's `text` module reads them from what the
// page answered.

import { read as marks } from '@nightworksio/lunarlight-textmark';

import type { Reason } from './error.ts';
import { type Limits, type Node, asString, listOf } from './frame.ts';
import {
    type Skipped,
    Unread,
    attempted,
    cut,
    listed,
    parted,
    placed,
    size,
    wrote,
} from './page.ts';
import type { Rect } from './plan.ts';

/**
 * Where a page has a marked text: in the text of an element or over several, or in the attribute of
 * this name.
 */
export type Place = 'text' | 'placeholder' | 'title' | 'aria-label' | 'alt' | 'value';

/** Every place, in the order Rust lists them. */
export const PLACES: readonly Place[] = [
    'text',
    'placeholder',
    'title',
    'aria-label',
    'alt',
    'value',
];

/** One marked text of a page. */
export interface Text {
    /**
     * The name its marker says, which is any text of 1 to 4096 bytes: more than a file may be
     * called by. A page may have it more than once.
     */
    readonly name: string;
    readonly place: Place;
    /** Where it is: what is seen of it, over all its lines, or the element whose attribute it is. */
    readonly rect: Rect;
    /** What its shot takes: the text and some of what is around it. */
    readonly around: Rect;
    /** Whether the marker after it is there. Where it is not, the page cut the text. */
    readonly whole: boolean;
    /** Why it was not shot, where it was not. */
    readonly skipped: Skipped | undefined;
    /** Its PNG, with a box drawn around the text, where it was shot. */
    readonly png: Uint8Array | undefined;
}

/**
 * What a page may have marked texts in that a run did not look into, so that none in it is taken
 * for one the page does not show.
 */
export interface PassedOver {
    /** The frames of another origin. */
    readonly frames: number;
    /** The closed shadow roots, where the browser said. */
    readonly closedRoots: number | undefined;
    /** The markers that were cut or changed, so that they name nothing. */
    readonly unreadable: number;
}

/** What a page was found to have. */
export interface Found {
    readonly texts: readonly Text[];
    readonly passedOver: PassedOver;
}

/**
 * The texts a page captured `width` by `height` said it has: what the finding function wrote, read
 * within `limits`, `most` at most, each with `margin` pixels of what is around it. Or the reason the
 * page fails for.
 */
export function found(
    text: string,
    page: { readonly width: number; readonly height: number },
    most: number,
    margin: number,
    limits: Limits,
): Found | Reason {
    return attempted(() => {
        const root = wrote(text, limits);
        const frames = size(root, 'frames');
        const items = listed(root, 'texts', most);
        const texts = items
            .map((item) => one(item, page, margin))
            .filter((read) => read !== undefined);
        const unreadable = items.length - texts.length;
        return { texts, passedOver: { frames, closedRoots: undefined, unreadable } };
    });
}

/**
 * One text as the finding function wrote it, `[marker, place, x, y, width, height, seen, whole]`, or
 * none where its marker names nothing.
 */
function one(
    item: Node,
    { width, height }: { readonly width: number; readonly height: number },
    margin: number,
): Text | undefined {
    const parts = listOf(item);
    const marker = asString(parts[0]);
    const place = PLACES.find((name) => name === asString(parts[1]));
    if (marker === undefined || place === undefined) {
        throw new Unread('bad_measure');
    }
    const bounded = placed(parted(parts.slice(2)));
    const [seen, whole] = [flag(parts[6]), flag(parts[7])];
    if (parts.length !== 8) {
        throw new Unread('bad_measure');
    }
    const name = marks(marker).marks[0]?.name;
    if (name === undefined) {
        return undefined;
    }
    const { rect, skipped: unshown } = cut(bounded, width, height);
    const skipped = seen ? unshown : 'hidden';
    const wider: Rect = {
        x: rect.x - margin,
        y: rect.y - margin,
        width: rect.width + 2 * margin,
        height: rect.height + 2 * margin,
    };
    const around = skipped === undefined ? cut(wider, width, height).rect : rect;
    return { name, place, rect, around, whole, skipped, png: undefined };
}

/** `node` as a yes or a no, written as JSON writes one. */
function flag(node: Node | undefined): boolean {
    if (typeof node?.said !== 'boolean') {
        throw new Unread('bad_measure');
    }
    return node.said;
}
