// What this package answers for a vector of `vectors/http/date/`, `retry-after/` and
// `structured/dictionary/`, here and inside workerd, as the Rust crate's `tests/vectors.rs`
// describes them.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    type Bare,
    type Item,
    type Member,
    type Parameters,
    StructuredError,
    dictionary,
    httpDate,
    retryAfter,
} from '../src/index.ts';

/** What this package answers for `input`: a date's `text`, a response's `headers`, or a `field`. */
export function answer(input: Fields): unknown {
    if ('text' in input) {
        fields(input, ['text']);
        return httpDate(text(input['text'])) ?? null;
    }
    if ('headers' in input) {
        fields(input, ['headers']);
        const headers = list(input['headers']).map((pair) => {
            const [name, value] = list(pair);
            return [text(name), text(value)] as const;
        });
        const wait = retryAfter(headers);
        return wait === undefined ? null : Math.trunc(Math.round(wait * 1e9) / 1e6);
    }
    fields(input, ['field']);
    try {
        const members = dictionary(text(input['field']));
        return { members: [...members].map(([key, member]) => [key, memberOf(member)]) };
    } catch (refused) {
        if (refused instanceof StructuredError) {
            return { malformed: refused.at };
        }
        throw refused;
    }
}

function memberOf(member: Member): unknown {
    return 'items' in member
        ? { inner: member.items.map(itemOf), parameters: parametersOf(member.parameters) }
        : itemOf(member);
}

function itemOf(item: Item): unknown {
    return { item: bareOf(item.bare), parameters: parametersOf(item.parameters) };
}

function parametersOf(parameters: Parameters): unknown {
    return [...parameters].map(([key, bare]) => [key, bareOf(bare)]);
}

function bareOf(bare: Bare): unknown {
    switch (bare.kind) {
        case 'decimal':
            return { decimal: bare.thousandths };
        case 'bytes':
            return { bytes: [...bare.value] };
        default:
            return { [bare.kind]: bare.value };
    }
}
