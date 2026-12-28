// What a call was refused for, as each test of the package asks it.
import type { BrowserError } from '../src/index.ts';

/** The kind and the offset `call` throws. */
export function refused(call: () => unknown): [string, number | undefined] {
    try {
        call();
    } catch (error) {
        const { kind, offset } = error as BrowserError;
        return [kind, offset];
    }
    throw new Error('it was not refused');
}
