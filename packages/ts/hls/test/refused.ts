// What the tests of this package ask of a refusal: its kind and its line, or its byte too.
import { PlaylistError } from '../src/index.ts';

/** The refusal `run` throws, which must be a `PlaylistError`. */
export function thrown(run: () => unknown): PlaylistError {
    try {
        run();
    } catch (error) {
        if (error instanceof PlaylistError) {
            return error;
        }
        throw error;
    }
    throw new Error('nothing was refused');
}
