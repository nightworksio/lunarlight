// What a test reads of a call that throws: what it threw, or the kind of the refusal it threw.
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

/** The `kind` of what `call` throws, or `undefined` where it throws nothing. */
export function kindOf(call: () => unknown): unknown {
    try {
        call();
    } catch (failed) {
        return (failed as { kind?: unknown }).kind;
    }
    return undefined;
}
