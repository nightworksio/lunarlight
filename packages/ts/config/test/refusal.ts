// What a test reads of a call this package refuses.
import { ConfigError } from '../src/index.ts';

/** The error `run` is refused with. */
export function refusal(run: () => unknown): ConfigError {
    try {
        run();
    } catch (error) {
        if (error instanceof ConfigError) {
            return error;
        }
        throw error;
    }
    throw new Error('it was not refused');
}
