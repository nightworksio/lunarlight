// What a run shoots, and the bounds it holds a page to, as the Rust crate's `plan` module does.

import { utf8 } from '@nightworksio/lunarlight-bytes';
import { Url } from '@nightworksio/lunarlight-url';

import { BrowserError } from './error.ts';
import { Limits } from './frame.ts';

/** The most pages a plan names. */
export const MOST_PAGES = 256;
/** The most bytes of an address a plan takes, in UTF-8. */
export const MOST_URL = 2048;
/** The most bytes of a marker. */
export const MOST_MARKER = 64;
/** The most bytes of an element's name. */
export const MOST_NAME = 64;
/** The most marked elements of a page a run shoots, unless the plan says otherwise. */
export const MOST_ELEMENTS = 64;
/** The longest side of a viewport and of a capture, in CSS pixels. */
export const MOST_SIDE = 16_384;
/** The furthest a coordinate or a size a page says may be from nothing, in CSS pixels. */
export const MOST_COORDINATE: number = 2 ** 24;
/** The attribute a run marks elements by, unless the plan says otherwise. */
export const MARKER = 'data-shot';
/** The viewport a page is laid out at, unless the plan says otherwise: its width and its height. */
export const VIEWPORT: readonly [number, number] = [1280, 800];
/** The device scale, in hundredths, unless the plan says otherwise: one device pixel to each. */
export const SCALE = 100;
/** The least device scale a plan takes, in hundredths. */
export const LEAST_SCALE = 25;
/** The most device scale a plan takes, in hundredths. */
export const MOST_SCALE = 800;
/** The milliseconds a page has, from its tab being asked for to its last capture. */
export const WITHIN = 30_000;

/** How far a page is loaded before it is measured: all of it, or its document alone. */
export type Wait = 'loaded' | 'parsed';

/** Every wait, in the order Rust lists them. */
export const WAITS: readonly Wait[] = ['loaded', 'parsed'];

/** A rectangle of a document, in whole CSS pixels from its top left. */
export interface Rect {
    readonly x: number;
    readonly y: number;
    readonly width: number;
    readonly height: number;
}

/**
 * A page's address: an `http` or `https` URL with no login, as a browser reads it.
 *
 * Its query may hold a token, so its text and its JSON are without its query and its fragment,
 * and it is held where an inspection shows nothing of it; {@link Address.expose} is all of it.
 */
export class Address {
    readonly #href: string;

    private constructor(href: string) {
        this.#href = href;
    }

    /** `text` read as a browser reads a URL, where it is one a run takes. */
    static read(text: string): Address | undefined {
        if (utf8(text).length > MOST_URL) {
            return undefined;
        }
        let url: Url;
        try {
            url = Url.parse(text);
        } catch {
            return undefined;
        }
        // An `http` or `https` URL that is read has a host: one without is no URL.
        const web = url.scheme() === 'http' || url.scheme() === 'https';
        return web && url.userinfo() === undefined ? new Address(url.exposeHref()) : undefined;
    }

    /** The whole address, its query included. */
    expose(): string {
        return this.#href;
    }

    /** The address without its query and its fragment. */
    shown(): string {
        // One piece is asked for, and a list of one is written as what it holds.
        return String(this.#href.split(/[?#]/, 1));
    }

    toString(): string {
        return this.shown();
    }

    toJSON(): string {
        return this.shown();
    }
}

/**
 * Whether `name` is an attribute name a run marks elements by: a lower-case ASCII letter, then
 * lower-case ASCII letters, digits and hyphens, {@link MOST_MARKER} bytes at most.
 *
 * An attribute's name in HTML is matched in lower case, and these are the characters of every
 * `data-` attribute a page is written with. None of them means anything to a selector, so the
 * measuring function finds the elements by the name as it is.
 */
export function isMarker(name: string): boolean {
    return name.length <= MOST_MARKER && /^[a-z][a-z0-9-]*$/.test(name);
}

/**
 * Whether `name` is one a run takes of an element: ASCII letters, digits, `.`, `_` and `-`, no dot
 * first, {@link MOST_NAME} bytes at most, and not empty. A file may have such a name anywhere, and
 * it names no directory.
 */
export function isName(name: string): boolean {
    return name.length <= MOST_NAME && /^[A-Za-z0-9_-][A-Za-z0-9._-]*$/.test(name);
}

/** What a plan is made with beside its pages, each the default where it is left out or undefined. */
export interface Options {
    /** The attribute a run marks elements by. */
    readonly marker?: string | undefined;
    /** The viewport's width and height, in CSS pixels. */
    readonly viewport?: readonly [number, number] | undefined;
    /** The device scale, in hundredths. */
    readonly scale?: number | undefined;
    /** How far a page is loaded before it is measured. */
    readonly wait?: Wait | undefined;
    /** The milliseconds a page is left to settle once it is loaded. */
    readonly settle?: number | undefined;
    /** The milliseconds a page has, from its tab being asked for to its last capture. */
    readonly within?: number | undefined;
    /** The most marked elements of a page a run shoots. */
    readonly mostElements?: number | undefined;
    /** The most a run reads of one frame. */
    readonly limits?: Limits | undefined;
}

/** What a run shoots: the pages, how each is laid out and waited for, and the bounds it is held to. */
export class Plan {
    /** The pages, in the order they are shot. */
    readonly urls: readonly Address[];
    readonly marker: string;
    readonly viewport: readonly [number, number];
    readonly scale: number;
    readonly wait: Wait;
    readonly settle: number;
    readonly within: number;
    readonly mostElements: number;
    readonly limits: Limits;

    /**
     * A plan to shoot the pages at `urls`, as `options` say.
     *
     * @throws {BrowserError} `no_pages`, `too_many_pages`, `bad_url` with the number of the page
     * whose address is not one a run takes, `bad_marker`, `bad_viewport` or `bad_scale`.
     */
    constructor(urls: readonly string[], options: Options = {}) {
        this.urls = urls.map((url, index) => {
            // The pages before it are read first, as Rust reads them in turn.
            if (index >= MOST_PAGES) {
                throw new BrowserError('too_many_pages');
            }
            const address = Address.read(url);
            if (address === undefined) {
                throw new BrowserError('bad_url', index);
            }
            return address;
        });
        if (urls.length === 0) {
            throw new BrowserError('no_pages');
        }
        this.marker = options.marker ?? MARKER;
        if (!isMarker(this.marker)) {
            throw new BrowserError('bad_marker');
        }
        this.viewport = options.viewport ?? VIEWPORT;
        if (
            !this.viewport.every((side) => Number.isInteger(side) && side >= 1 && side <= MOST_SIDE)
        ) {
            throw new BrowserError('bad_viewport');
        }
        this.scale = options.scale ?? SCALE;
        if (!Number.isInteger(this.scale) || this.scale < LEAST_SCALE || this.scale > MOST_SCALE) {
            throw new BrowserError('bad_scale');
        }
        this.wait = options.wait ?? 'loaded';
        this.settle = options.settle ?? 0;
        this.within = options.within ?? WITHIN;
        this.mostElements = options.mostElements ?? MOST_ELEMENTS;
        this.limits = options.limits ?? new Limits();
    }
}
