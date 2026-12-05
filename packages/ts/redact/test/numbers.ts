/**
 * Numbers below what is asked for, which look random and are the same on every run, so a text that
 * fails a test fails it again.
 */
export function numbers(seed: number): (most: number) => number {
    let state = seed;
    return (most) => {
        state ^= state << 13;
        state ^= state >>> 17;
        state ^= state << 5;
        return (state >>> 0) % most;
    };
}
