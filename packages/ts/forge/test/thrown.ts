// What the forge's tests ask of a call that may be refused.
import { ForgeError, type Kind } from '../src/index.ts';

/** The kind of what `asked` throws, or nothing where it throws nothing. */
export function kindOf(asked: () => unknown): Kind | undefined {
    try {
        asked();
    } catch (error) {
        if (error instanceof ForgeError) {
            return error.kind;
        }
        throw error;
    }
    return undefined;
}

/** The refusal `asked` throws. */
export function refused(asked: () => unknown): ForgeError {
    try {
        asked();
    } catch (error) {
        if (error instanceof ForgeError) {
            return error;
        }
        throw error;
    }
    throw new Error('it was not refused');
}
