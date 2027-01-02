// What this package answers for a vector of `vectors/http/received/`, as the Rust crate's
// `tests/vectors/received.rs` describes them: the headers of a message that came from elsewhere, as
// they are printed by the set of headers that are shown.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import { type Headers, ShownHeaders, receivedHeaders, shownHeaders } from '../src/index.ts';

/** The set of shown headers a case makes, and none where it makes none. */
function setOf(given: unknown): ShownHeaders | undefined {
    if (given === undefined) {
        return undefined;
    }
    const made = fields(given, ['none', 'with', 'without']);
    const first = made['none'] === true ? ShownHeaders.NONE : ShownHeaders.STANDARD;
    const added = list(made['with']).reduce<ShownHeaders>(
        (shown, name) => shown.with(text(name)),
        first,
    );
    return list(made['without']).reduce<ShownHeaders>(
        (shown, name) => shown.without(text(name)),
        added,
    );
}

/** Each header of a case as it is printed. */
export function received(input: Fields): unknown {
    const given = fields(input, ['case', 'headers', 'shown']);
    const headers: Headers = list(given['headers']).map((pair) => {
        const [name, value] = list(pair);
        return [text(name), text(value)];
    });
    return shownHeaders(receivedHeaders(headers, setOf(given['shown'])));
}
