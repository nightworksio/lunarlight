// The kind a refusal is thrown with, which each test of this package reads its refusals by.
import { WebAuthnError } from '../src/index.ts';

/** The kind `run` throws, or `taken` where it throws nothing. */
export function thrown(run: () => unknown): string {
    try {
        run();
    } catch (error) {
        return error instanceof WebAuthnError ? error.kind : String(error);
    }
    return 'taken';
}
