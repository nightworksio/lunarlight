// What this package answers for a vector of `vectors/http/date/`, `retry-after/`,
// `structured/dictionary/`, `host/` and `resolve/`, here and inside workerd, as the Rust crate's
// `tests/vectors.rs` describes them.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    type Bare,
    HostName,
    HostNameError,
    type Item,
    type Member,
    type Parameters,
    StructuredError,
    dictionary,
    httpDate,
    resolve,
    retryAfter,
} from '../src/index.ts';

/**
 * What this package answers for `input`: a host's `name` with the `case` it is of, a `reference`
 * and its `base`, a date's `text`, a response's `headers`, or a `field`.
 */
export function answer(input: Fields): unknown {
    if ('name' in input) {
        return host(input);
    }
    if ('reference' in input) {
        fields(input, ['base', 'reference']);
        return resolve(text(input['base']), text(input['reference'])) ?? null;
    }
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

/** What a host name below `host/` reads as, the fault it is refused for, or whether it is another. */
function host(input: Fields): unknown {
    const path = text(input['case']);
    if (path.startsWith('host/same/')) {
        fields(input, ['case', 'name', 'other']);
        return HostName.of(text(input['name'])).same(HostName.of(text(input['other'])));
    }
    fields(input, ['case', 'name']);
    try {
        const name = HostName.of(text(input['name']));
        if (!path.startsWith('host/read/')) {
            throw new TypeError(`${path} names a host name, which is no refusal`);
        }
        return { folded: name.folded(), rooted: name.rooted(), labels: name.labels() };
    } catch (refused) {
        if (refused instanceof HostNameError && path.startsWith('host/refused/')) {
            return { kind: refused.kind, at: refused.at };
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
