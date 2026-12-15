// The constants the Rust crate `lunarlight-url` writes into its `tables.json`, which a test holds
// these to.

/** The special schemes and their default ports (URL Standard, section 4.1). `file` has none. */
export const SPECIAL_SCHEMES: readonly (readonly [string, number | null])[] = [
    ['ftp', 21],
    ['file', null],
    ['http', 80],
    ['https', 443],
    ['ws', 80],
    ['wss', 443],
];
