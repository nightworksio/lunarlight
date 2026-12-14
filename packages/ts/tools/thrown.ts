// What a test reads of a call that throws, or of work that is rejected: what it threw, or the kind
// of the refusal it threw.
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

/** What `work` is rejected with; the test fails where `work` settles with a value. */
export async function rejected(work: unknown): Promise<unknown> {
    try {
        await work;
    } catch (error) {
        return error;
    }
    throw new Error('nothing was rejected');
}

/** The `kind` of what `call` throws, or `undefined` where it throws nothing. */
export function kindOf(call: () => unknown): unknown {
    try {
        call();
    } catch (error_) {
        return (error_ as { kind?: unknown }).kind;
    }
    return undefined;
}
