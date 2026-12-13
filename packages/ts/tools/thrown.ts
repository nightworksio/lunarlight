// What a test reads of a call that throws.
// Every package's tests catch what was thrown so, and read it here.

/** What `call` throws; the test fails where `call` throws nothing. */
export function thrown(call: () => unknown): unknown {
    try {
        call();
    } catch (error) {
        return error;
    }
    throw new Error('nothing was thrown');
}
