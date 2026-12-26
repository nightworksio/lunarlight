// Why something is refused, as the tests write it.
import { CloudEventError } from '../src/index.ts';

/** The kind `make` is refused by and the attribute it names, and nothing where it is not refused. */
export function refusal(make: () => unknown): string | undefined {
    try {
        make();
        return undefined;
    } catch (error) {
        if (!(error instanceof CloudEventError)) {
            throw error;
        }
        return error.attribute === undefined ? error.kind : `${error.kind} ${error.attribute}`;
    }
}
