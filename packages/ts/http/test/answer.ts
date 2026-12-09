// What this package answers for a vector of `vectors/http/date/`, `retry-after/`,
// `structured/dictionary/`, `host/`, `resolve/`, `base/`, `rate-limit/`, `link/`, `percent/` and `media/`, here and inside
// workerd, as the Rust crate's `tests/vectors.rs` describes them.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    type Bare,
    Base,
    type Headers,
    HostName,
    HostNameError,
    type Item,
    type Link,
    MediaType,
    type Member,
    type Parameters,
    PercentError,
    StructuredError,
    dictionary,
    httpDate,
    linksOf,
    originOf,
    percentDecode,
    percentDecodeText,
    percentEncode,
    type Plain,
    rateLimitWait,
    rateLimited,
    resolve,
    retryAfter,
} from '../src/index.ts';

/**
 * What this package answers for `input`: a host's `name`, a base's, a rate limit's or a link's case
 * with the `case` it is of, a `reference` and its `base`, a date's `text`, a response's `headers`, or a
 * `field`.
 */
export function answer(input: Fields): unknown {
    if ('name' in input) {
        return host(input);
    }
    const path = typeof input['case'] === 'string' ? input['case'] : '';
    if (path.startsWith('base/')) {
        return base(input, path);
    }
    if (path.startsWith('rate-limit/')) {
        fields(input, ['case', 'status', 'headers']);
        const status = input['status'];
        if (typeof status !== 'number') {
            throw new TypeError(`${JSON.stringify(status)} is no status`);
        }
        const response = { status, headers: headersOf(input), body: '' };
        return { limited: rateLimited(response), wait: millis(rateLimitWait(response)) };
    }
    if (path.startsWith('media/')) {
        fields(input, ['case', 'text']);
        const media = MediaType.parse(text(input['text']));
        return media === undefined
            ? null
            : {
                  essence: media.essence(),
                  type: media.type(),
                  subtype: media.subtype(),
                  suffix: media.suffix() ?? null,
                  json: media.isJson(),
                  xml: media.isXml(),
                  parameters: media.parameters(),
                  written: media.written(),
              };
    }
    if (path.startsWith('percent/')) {
        return percent(input, path);
    }
    if (path.startsWith('link/')) {
        fields(input, ['case', 'headers']);
        return linksOf({ status: 200, headers: headersOf(input), body: '' }).map(shown);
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
        return millis(retryAfter(headersOf(input)));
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

/** What a case below `base/` asks: how a text reads, whether a URL is below a base, or an origin. */
function base(input: Fields, path: string): unknown {
    if (path.startsWith('base/origin/')) {
        fields(input, ['case', 'url']);
        return originOf(text(input['url'])) ?? null;
    }
    if (path.startsWith('base/below/')) {
        fields(input, ['case', 'base', 'url']);
        return Base.new(text(input['base']), 'allowed').holds(text(input['url']));
    }
    if (!path.startsWith('base/read/')) {
        throw new TypeError(`${path} is no case of a base`);
    }
    fields(input, ['case', 'text', 'plain', 'endpoint']);
    const written = text(input['plain']);
    if (!['refused', 'loopback', 'allowed'].includes(written)) {
        throw new TypeError(`no such plain: ${written}`);
    }
    const plain = written as Plain;
    // A refusal is a `BaseError`, whose kind the runner answers with.
    const read =
        input['endpoint'] === true
            ? Base.endpoint(text(input['text']), plain)
            : Base.new(text(input['text']), plain);
    return { origin: read.origin(), path: read.path(), query: read.query() ?? null };
}

/** What a case below `percent/` asks: a text encoded, decoded into its bytes, or decoded strictly. */
function percent(input: Fields, path: string): unknown {
    if (path.startsWith('percent/encode/')) {
        fields(input, ['case', 'text', 'kept']);
        const kept = input['kept'] === undefined ? '' : text(input['kept']);
        return percentEncode(text(input['text']), kept);
    }
    fields(input, ['case', 'text']);
    if (path.startsWith('percent/decode/')) {
        return [...percentDecode(text(input['text']))];
    }
    if (!path.startsWith('percent/text/')) {
        throw new TypeError(`${path} is no case of percent-encoding`);
    }
    try {
        return percentDecodeText(text(input['text']));
    } catch (refused) {
        if (refused instanceof PercentError) {
            return { kind: refused.kind, at: refused.at };
        }
        throw refused;
    }
}

/** A link as a vector writes it: its target, its relations and its parameters, all exposed. */
function shown(link: Link): unknown {
    return {
        target: link.target().expose(),
        relations: link.relations(),
        parameters: link.parameters().map(([name, value]) => [name, value.expose()]),
    };
}

/** The headers of a vector, each name and value. */
function headersOf(input: Fields): Headers {
    return list(input['headers']).map((pair) => {
        const [name, value] = list(pair);
        return [text(name), text(value)] as const;
    });
}

/** A wait in seconds as a vector holds it: its whole milliseconds, as Rust's `Duration` counts them. */
function millis(wait: number | undefined): number | null {
    return wait === undefined ? null : Math.trunc(Math.round(wait * 1e9) / 1e6);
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
