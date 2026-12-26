// What this package answers for a vector of `vectors/http/coding/`, as the Rust crate's
// `tests/vectors.rs` describes them.

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';

import { chosenCoding, varying, weakenedTag } from '../src/index.ts';

/** The answer to the case of a content coding at `path`. */
export function coding(input: Fields, path: string): unknown {
    if (path.startsWith('coding/choose/')) {
        fields(input, ['case', 'field', 'offered']);
        const offered = list(input['offered']).map(text);
        return chosenCoding(optional(input['field']), offered) ?? null;
    }
    if (path.startsWith('coding/vary/')) {
        fields(input, ['case', 'field', 'name']);
        return varying(optional(input['field']), text(input['name']));
    }
    if (!path.startsWith('coding/weakened/')) {
        throw new TypeError(`${path} is no case of a content coding`);
    }
    fields(input, ['case', 'text']);
    return weakenedTag(text(input['text'])) ?? null;
}
