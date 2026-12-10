// A source of random bytes, which a caller passes in place of the host's own, so that a test draws
// the bytes it chooses and a runtime with a source of its own uses it.

/** Fills its bytes with random ones, or throws where it has none to give. */
export type Random = (bytes: Uint8Array<ArrayBuffer>) => void;

/** The host's own source of random bytes: the one a caller that passes none draws from. */
export const HOST_RANDOM: Random = (bytes) => {
    crypto.getRandomValues(bytes);
};
