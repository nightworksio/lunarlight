// A header held to what can be written as one header, as the Rust crate's `Headers` holds one: a
// name that is a token of RFC 9110 and a value with no carriage return, line feed or NUL in it. A
// client that writes either as it is would end the header there and read the rest, which may be
// what a caller was sent, as a header of its own or as a request of its own, and whether a client
// refuses one is its own check. So one is refused here, where it is given, and a request carrying
// one is not sent.

import { RefusedAt, utf8 } from '@nightworksio/lunarlight-bytes';

import type { HttpRequest } from './flow.ts';

/** What makes a header one that cannot be written as one header, by its name in every language. */
export type HeaderKind = 'name' | 'value';

const SAYS: Readonly<Record<HeaderKind, string>> = {
    name: "a header's name is a token of RFC 9110",
    value: "a header's value holds no carriage return, line feed or NUL",
};

/**
 * Why a header cannot be written as one header, and the byte of its name or its value the fault is
 * at. It holds neither: the value may be a credential, and the name be made of one.
 */
export class HeaderError extends RefusedAt<HeaderKind> {
    override readonly name = 'HeaderError';

    /** @internal */
    constructor(kind: HeaderKind, at: number) {
        super(kind, SAYS[kind], at);
    }
}

/**
 * Why the header `name: value` cannot be written as one header, or nothing where it can: a name that
 * is no token (section 5.6.2), or a value that holds a carriage return, a line feed or a NUL, each of
 * which a client may read as the end of the header. The name is read first. Every character of a
 * name before its fault is one byte, so its place is its byte; a value's is counted in UTF-8.
 */
export function unwritable(name: string, value: string): HeaderError | undefined {
    const named = name === '' ? 0 : /[^!#$%&'*+\-.^_`|~0-9A-Za-z]/.exec(name)?.index;
    if (named !== undefined) {
        return new HeaderError('name', named);
    }
    const at = /[\r\n\0]/.exec(value)?.index;
    return at === undefined ? undefined : new HeaderError('value', utf8(value.slice(0, at)).length);
}

/**
 * Why `request` cannot be sent, or nothing where it can: the first of its headers that cannot be
 * written as one header. A request given its headers through `withHeader` and `replacing` holds
 * none, but one written as a value may; `run` sends none, and a client of the caller's asks this
 * first.
 */
export function unsendable(request: HttpRequest): HeaderError | undefined {
    for (const [name, value] of request.headers) {
        const fault = unwritable(name, value.expose());
        if (fault !== undefined) {
            return fault;
        }
    }
    return undefined;
}
