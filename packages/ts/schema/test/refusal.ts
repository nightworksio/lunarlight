// What a test of a refusal reads: the error a call that must refuse threw.
import { SchemaError } from '../src/index.ts';

/** What `attempt` refuses. */
export function refusal(attempt: () => unknown): SchemaError {
    try {
        attempt();
    } catch (error) {
        if (error instanceof SchemaError) {
            return error;
        }
        throw error;
    }
    throw new Error('nothing was refused');
}
