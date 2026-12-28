// What a run shoots, and the bounds it holds a page to, as the Rust crate's `plan` module does.

import { Address } from './address.ts';
import { BrowserError } from './error.ts';
import { Limits } from './frame.ts';
import { type Step, prepared } from './step.ts';

/** The most pages a plan names. */
export const MOST_PAGES = 256;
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

/** The most marked texts of a page a run shoots, unless the plan says otherwise. */
export const MOST_TEXTS = 256;
/** How many CSS pixels of what is around a marked text its shot shows, unless the plan says otherwise. */
export const MARGIN = 48;
/** The most a plan shows around a marked text. */
export const MOST_MARGIN = 1024;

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
    /**
     * Where it is given, the texts of each page that carry a name in the markers of
     * `lunarlight-textmark` are looked for, and each that is seen is shot with a box around it.
     */
    readonly texts?:
        { readonly margin?: number | undefined; readonly most?: number | undefined } | undefined;
    /**
     * What is done before the first page, once, in a tab of its own that has the time a page has.
     * What the browser keeps of it, its cookies and its storage, is there for every page; what a tab
     * keeps for itself, its `sessionStorage`, is not. A step that cannot be carried out ends the
     * run, every page failed as `not_prepared`.
     */
    readonly steps?: readonly Step[] | undefined;
}

/** How a plan's marked texts are shot. */
export interface Texts {
    /** How many CSS pixels of what is around a text its shot shows. */
    readonly margin: number;
    /** The most marked texts of a page; one that has more fails as `too_many`. */
    readonly most: number;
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
    /** How the marked texts are shot, where they are looked for. */
    readonly texts: Texts | undefined;
    /** What is done before the pages. */
    readonly steps: readonly Step[];

    /**
     * A plan to shoot the pages at `urls`, as `options` say.
     *
     * @throws {BrowserError} `no_pages`, `too_many_pages`, `bad_url` with the number of the page
     * whose address is not one a run takes, `bad_marker`, `bad_viewport`, `bad_scale`, `bad_margin`,
     * `bad_steps` for steps that do not begin by going somewhere, that end by filling or clicking, or
     * that are more than a plan takes, or `misdirected` for a value that is bound to its hosts and
     * filled in at another.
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
        this.texts = options.texts && {
            margin: options.texts.margin ?? MARGIN,
            most: options.texts.most ?? MOST_TEXTS,
        };
        const margin = this.texts?.margin ?? MARGIN;
        if (!Number.isInteger(margin) || margin < 0 || margin > MOST_MARGIN) {
            throw new BrowserError('bad_margin');
        }
        this.steps = prepared(options.steps ?? []);
    }
}
