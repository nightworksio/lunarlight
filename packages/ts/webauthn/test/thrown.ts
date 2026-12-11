// The kind a refusal is thrown with, which each test of this package reads its refusals by.
import { WebAuthnError } from '../src/index.ts';

/** What `run` answers, or the kind it throws. */
export function answered<T>(run: () => T): T | string {
    try {
        return run();
    } catch (error) {
        return error instanceof WebAuthnError ? error.kind : String(error);
    }
}

/** The kind `run` throws, or `taken` where it throws nothing. */
export function thrown(run: () => unknown): string {
    return answered(() => {
        run();
        return 'taken';
    });
}
