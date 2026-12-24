// What a test asks of a refusal: the kind it is refused with.
import { expect } from 'vitest';

import { GlobError, type Kind } from '../src/index.ts';

/** The kind `run` throws, or nothing where it throws none. */
export function refused(run: () => unknown): Kind | undefined {
    try {
        run();
        return undefined;
    } catch (error) {
        expect(error).toBeInstanceOf(GlobError);
        return (error as GlobError).kind;
    }
}
