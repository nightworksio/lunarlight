// A source of random bytes, which a caller passes in place of the host's own, so that a test draws
// the bytes it chooses and a runtime with a source of its own uses it.

/** Fills its bytes with random ones, or throws where it has none to give. */
export type Random = (bytes: Uint8Array<ArrayBuffer>) => void;

/** The host's own source of random bytes: the one a caller that passes none draws from. */
export const HOST_RANDOM: Random = (bytes) => {
    crypto.getRandomValues(bytes);
};

/**
 * Two random bytes from `random`, the host's own where none is given, read as a big-endian number
 * from 0 to 65,535, as the Rust crate `lunarlight-rand` draws one; or nothing where it has none to
 * give: a draw only spreads a wait, so what cannot draw waits all of it rather than stopping.
 */
export function draw(random: Random = HOST_RANDOM): number | undefined {
    const bytes = new Uint8Array(2);
    try {
        random(bytes);
    } catch {
        return undefined;
    }
    return new DataView(bytes.buffer).getUint16(0);
}
