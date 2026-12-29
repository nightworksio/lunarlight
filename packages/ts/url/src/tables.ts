// The constants the Rust crate `lunarlight-url` writes into its `tables.json`, which a test holds
// these to.

/**
 * The most bytes of UTF-8 of a text read as a URL, counted as it is given: a text longer is
 * refused before the platform reads it, as the crate refuses it.
 */
export const MOST_URL_BYTES = 65_536;

/** The special schemes and their default ports (URL Standard, section 4.1). `file` has none. */
export const SPECIAL_SCHEMES: readonly (readonly [string, number | null])[] = [
    ['ftp', 21],
    ['file', null],
    ['http', 80],
    ['https', 443],
    ['ws', 80],
    ['wss', 443],
];
