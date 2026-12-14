// The elements HTML treats apart, by name, as the `xml` crate's HTML reader names them.
//
// HTML compares names without regard to ASCII case, and every name it treats apart is short and
// ASCII. A name is folded once, and each set below is a test of the folded name.

import { lower } from '@nightworksio/lunarlight-bytes';

/** The longest name HTML treats apart, `annotation-xml`, with room to spare. */
const LONGEST = 16;

/**
 * The name `written` stands for, whatever its case, `length` bytes of UTF-8 long: folded to ASCII
 * lower case, or the empty name, which no set holds, for one too long to be any of them.
 */
export function folded(written: string, length: number): string {
    return length > LONGEST ? '' : lower(written);
}

/** Whether `one` and `other` are the same, whatever their ASCII case, as HTML compares a name. */
export function sameAscii(one: string, other: string): boolean {
    return lower(one) === lower(other);
}

/**
 * The namespace an element is in. HTML's parser puts the elements of an `<svg>` or a `<math>` in a
 * namespace of their own, where a tag can close itself and none holds raw text.
 */
export type Space = 'html' | 'svg' | 'math';

/**
 * What the text of an element is, when it is not markup: `text` up to its end tag, references not
 * read; `escapable` up to its end tag, its references read; `script`, whose end tag does not count
 * inside a `<!--` that holds a `<script>`; and `plain`, everything to the end of the document.
 */
export type Raw = 'text' | 'escapable' | 'script' | 'plain';

/** A set of folded names. */
const set = (names: string): ReadonlySet<string> => new Set(names.split(' '));

const VOID = set(
    'area base basefont bgsound br col embed frame hr image img input keygen link meta param ' +
        'source track wbr',
);

const SPECIAL = set(
    'address applet area article aside base basefont bgsound blockquote body br button ' +
        'caption center col colgroup dd details dir div dl dt embed fieldset figcaption figure ' +
        'footer form frame frameset h1 h2 h3 h4 h5 h6 head header hgroup hr html iframe img ' +
        'input keygen li link listing main marquee menu meta nav noembed noframes noscript ' +
        'object ol p param plaintext pre script search section select source style summary ' +
        'table tbody td template textarea tfoot th thead title tr track ul wbr xmp',
);

const HTML_BOUNDARY = set('applet caption html table td th marquee object template');

const MATH_TEXT = set('mi mo mn ms mtext');

const CLOSES_P = set(
    'address article aside blockquote center details dialog dir div dl fieldset figcaption ' +
        'figure footer header hgroup listing main menu nav ol p pre search section summary ul',
);

const IN_SCOPE = set('applet body button dd dialog dt form html marquee object select');

const HEADING = set('h1 h2 h3 h4 h5 h6');

const IMPLIED = set('dd dt li optgroup option p rb rp rt rtc');

const HEAD_CONTENT = set(
    'base basefont bgsound link meta noframes noscript script style template title html head',
);

const TABLE_PART = set('caption col colgroup tbody td tfoot th thead tr');

const SECTION = set('tbody thead tfoot');

const BREAKS_OUT = set(
    'b big blockquote body br center code dd div dl dt em embed head hr i img li listing menu ' +
        'meta nobr ol p pre ruby s small span strong strike sub sup table tt u ul var',
);

/**
 * An element with no content and no end tag. Its end is where its start tag ends, whether it is
 * written `<br>` or `<br/>`.
 */
export const isVoid = (name: string): boolean => VOID.has(name);

/**
 * What the content of an HTML element is read as, when it is not markup. `noscript` is read as a
 * browser with scripts on reads it.
 */
export function rawOf(name: string): Raw | undefined {
    switch (name) {
        case 'style':
        case 'xmp':
        case 'iframe':
        case 'noembed':
        case 'noframes':
        case 'noscript':
            return 'text';
        case 'title':
        case 'textarea':
            return 'escapable';
        case 'script':
            return 'script';
        case 'plaintext':
            return 'plain';
        default:
            return undefined;
    }
}

/**
 * The elements WHATWG calls special: an end tag for another element does not reach past one, and
 * a list item looks no further than one.
 */
export const isSpecial = (name: string, space: Space): boolean =>
    space === 'html' ? SPECIAL.has(name) : isBoundary(name, space);

/** The elements past which nothing is in scope, in every kind of scope but a table's. */
export function isBoundary(name: string, space: Space): boolean {
    switch (space) {
        case 'html':
            return HTML_BOUNDARY.has(name);
        case 'math':
            return isMathText(name) || name === 'annotation-xml';
        case 'svg':
            return name === 'foreignobject' || name === 'desc' || name === 'title';
    }
}

/** A `MathML` element whose content is read as HTML, but for `mglyph` and `malignmark`. */
export const isMathText = (name: string): boolean => MATH_TEXT.has(name);

/** A start tag that closes an open `p` first. */
export const closesP = (name: string): boolean => isHeading(name) || CLOSES_P.has(name);

/** An end tag that closes its element only when one is in scope, and is passed over otherwise. */
export const endsInScope = (name: string): boolean =>
    IN_SCOPE.has(name) || (closesP(name) && !isHeading(name) && name !== 'p');

/** `h1` to `h6`. An end tag of one closes any of them. */
export const isHeading = (name: string): boolean => HEADING.has(name);

/**
 * An element whose end tag may be left out wherever the next tag cannot be in it: what WHATWG
 * generates implied end tags for.
 */
export const isImplied = (name: string): boolean => IMPLIED.has(name);

/** What may stand in `head`. Anything else ends it. */
export const isHeadContent = (name: string): boolean => HEAD_CONTENT.has(name);

/** The parts of a table that a table's own rules place. */
export const isTablePart = (name: string): boolean => TABLE_PART.has(name);

/** `tbody`, `thead` and `tfoot`. */
export const isSection = (name: string): boolean => SECTION.has(name);

/** An HTML element that ends the SVG or `MathML` it is written in, and everything open in it. */
export const breaksOut = (name: string, fontStyled: boolean): boolean =>
    isHeading(name) || BREAKS_OUT.has(name) || (name === 'font' && fontStyled);
