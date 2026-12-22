/** Fills its bytes with random ones, or throws where it has none to give. */
export type Random = (bytes: Uint8Array<ArrayBuffer>) => void;
/** The host's own source of random bytes: the one a caller that passes none draws from. */
export declare const HOST_RANDOM: Random;
/**
 * Two random bytes from `random`, the host's own where none is given, read as a big-endian number
 * from 0 to 65,535, as the Rust crate `lunarlight-rand` draws one; or nothing where it has none to
 * give: a draw only spreads a wait, so what cannot draw waits all of it rather than stopping.
 */
export declare function draw(random?: Random): number | undefined;
