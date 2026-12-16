// The tags this package knows: the form of each one's value, which kind of playlist it belongs
// to, whether it may appear more than once, and which of its attributes are addresses.
//
// The names are matched exactly, as RFC 8216 §4.1 says tags are: case sensitive. A line that would
// be a known tag in another case is a comment to the player as much as to this reader, and is
// reported as skipped for it, so a caller that must refuse what some lenient reader might fetch
// can.
//
// An attribute is an address because its tag's section says so, and for no other reason: not
// because its name ends in `URI`, and not because its value looks like one. The sections are RFC
// 8216's and its second edition's (`draft-pantos-hls-rfc8216bis`), with the interstitial and
// preloading classes of `EXT-X-DATERANGE` from that draft's appendices D and F.

/**
 * The form of a tag's value: none and no `:`, a decimal integer, an enumerated string, `EXTINF`'s
 * duration and title, `EXT-X-BYTERANGE`'s length and offset, text that is not empty, or an
 * attribute list.
 */
export type Form = 'bare' | 'integer' | 'enumerated' | 'inf' | 'byte_range' | 'text' | 'attributes';

/**
 * Which kind of playlist a tag belongs to (RFC 8216 §4.3): either, a media playlist, with its
 * segments' and its metadata's tags, or a multivariant playlist.
 */
export type Group = 'either' | 'media' | 'multivariant';

/** What this package knows of one tag. */
export interface Known {
    readonly name: string;
    readonly form: Form;
    readonly group: Group;
    /** Whether a playlist may hold it once at most. */
    readonly once: boolean;
    /** The attributes that are addresses, whatever the tag's other attributes say. */
    readonly addresses: readonly string[];
}

/** The one attribute most tags name an address with. */
const URI = ['URI'];

/** Every tag known, in the order of the second edition's sections, as the Rust crate lists them. */
export const TAGS: readonly Known[] = (
    [
        ['EXTM3U', 'bare', 'either', true, []],
        ['EXT-X-VERSION', 'integer', 'either', true, []],
        ['EXT-X-INDEPENDENT-SEGMENTS', 'bare', 'either', true, []],
        ['EXT-X-START', 'attributes', 'either', true, []],
        ['EXT-X-DEFINE', 'attributes', 'either', false, []],
        ['EXT-X-TARGETDURATION', 'integer', 'media', true, []],
        ['EXT-X-MEDIA-SEQUENCE', 'integer', 'media', true, []],
        ['EXT-X-DISCONTINUITY-SEQUENCE', 'integer', 'media', true, []],
        ['EXT-X-ENDLIST', 'bare', 'media', true, []],
        ['EXT-X-PLAYLIST-TYPE', 'enumerated', 'media', true, []],
        ['EXT-X-I-FRAMES-ONLY', 'bare', 'media', true, []],
        ['EXT-X-PART-INF', 'attributes', 'media', true, []],
        ['EXT-X-SERVER-CONTROL', 'attributes', 'media', true, []],
        ['EXTINF', 'inf', 'media', false, []],
        ['EXT-X-BYTERANGE', 'byte_range', 'media', false, []],
        ['EXT-X-DISCONTINUITY', 'bare', 'media', false, []],
        ['EXT-X-KEY', 'attributes', 'media', false, URI],
        ['EXT-X-MAP', 'attributes', 'media', false, URI],
        ['EXT-X-PROGRAM-DATE-TIME', 'text', 'media', false, []],
        ['EXT-X-GAP', 'bare', 'media', false, []],
        ['EXT-X-BITRATE', 'integer', 'media', false, []],
        ['EXT-X-PART', 'attributes', 'media', false, URI],
        // Its addresses depend on its class; see `addressesOf`.
        ['EXT-X-DATERANGE', 'attributes', 'media', false, []],
        ['EXT-X-SKIP', 'attributes', 'media', false, []],
        ['EXT-X-PRELOAD-HINT', 'attributes', 'media', false, URI],
        ['EXT-X-RENDITION-REPORT', 'attributes', 'media', false, URI],
        ['EXT-X-MEDIA', 'attributes', 'multivariant', false, URI],
        ['EXT-X-STREAM-INF', 'attributes', 'multivariant', false, []],
        ['EXT-X-I-FRAME-STREAM-INF', 'attributes', 'multivariant', false, URI],
        ['EXT-X-SESSION-DATA', 'attributes', 'multivariant', false, URI],
        ['EXT-X-SESSION-KEY', 'attributes', 'multivariant', false, URI],
        ['EXT-X-CONTENT-STEERING', 'attributes', 'multivariant', true, ['SERVER-URI']],
    ] as const
).map(([name, form, group, once, addresses]) => ({ name, form, group, once, addresses }));

/** The tags known, by their exact names. */
const BY_NAME: ReadonlyMap<string, Known> = new Map(TAGS.map((known) => [known.name, known]));

/** What is known of the tag `name`, matched exactly. */
export function known(name: string): Known | undefined {
    return BY_NAME.get(name);
}

/**
 * The attributes that are addresses of an `EXT-X-DATERANGE` of each class that has any, by the
 * class: an interstitial's (appendix D.2) and a preloading one's (appendix F). Its client
 * attributes mean what their class says, and an address in one class is text in any other.
 */
export const CLASSES: ReadonlyMap<string | undefined, readonly string[]> = new Map([
    ['com.apple.hls.interstitial', ['X-ASSET-URI', 'X-ASSET-LIST']],
    ['com.apple.hls.preload', ['X-URI']],
]);

/**
 * The attributes of `known` that are addresses, where its quoted `CLASS` is `classed`. Only
 * `EXT-X-DATERANGE` has a class.
 */
export function addressesOf(known: Known, classed: string | undefined): readonly string[] {
    const byClass = known.name === 'EXT-X-DATERANGE' ? CLASSES.get(classed) : undefined;
    return byClass ?? known.addresses;
}

/**
 * The attributes starting with `REQ-` that each tag knows, by the attribute. A tag with any other
 * is one a client must ignore (§6.3.1 of the second edition), as this reader does.
 */
export const REQUIRED: ReadonlyMap<string, readonly string[]> = new Map([
    ['REQ-VIDEO-LAYOUT', ['EXT-X-STREAM-INF', 'EXT-X-I-FRAME-STREAM-INF']],
]);

/** Whether a tag of `name` knows its attribute `attribute`, which starts with `REQ-`. */
export function knowsRequired(name: string, attribute: string): boolean {
    return REQUIRED.get(attribute)?.includes(name) === true;
}
