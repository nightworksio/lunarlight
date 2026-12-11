// A header held to what can be written as one header, as the Rust crate's `Headers` holds one: a
// name that is a token of RFC 9110 and a value that is a field-value of it. A client that writes a
// line end as it is would end the header there and read the rest, which may be what a caller was
// sent, as a header of its own or as a request of its own; and the clients part on the rest of what
// a field-value refuses, one refusing a control byte that another sends, or trimming a space at an
// end that another keeps, so the same request would go out as different bytes. So one is refused
// here, where it is given, and a request carrying one is not sent.

import { RefusedAt, utf8 } from '@nightworksio/lunarlight-bytes';

import type { HttpRequest } from './flow.ts';

/** What makes a header one that cannot be written as one header, by its name in every language. */
export type HeaderKind = 'name' | 'value';

const SAYS: Readonly<Record<HeaderKind, string>> = {
    name: "a header's name is a token of RFC 9110",
    value: "a header's value holds no control byte but a tab, and no white space at either end",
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
 * Why the header `name: value` cannot be written as one header, or nothing where it can, as the Rust
 * crate's `Headers::unwritable` says: the rule every header is held to, for whatever else writes or
 * reads one, such as a recording of a request.
 *
 * The name is a token of RFC 9110 (section 5.6.2). The value is a field-value of it (section 5.5):
 * no control character but a tab, and no space or tab at either end. A carriage return, a line feed
 * or a NUL may end the header in a client that writes it as it is; another control character is
 * refused by one client and sent by another; and a space at an end is trimmed by one and kept by
 * another. A character past ASCII is kept, as RFC 9110 keeps it. The name is read first, and the
 * fault is at the first character that breaks the rule. Every character of a name before its fault
 * is one byte, so its place is its byte; a value's is counted in UTF-8.
 */
export function unwritable(name: string, value: string): HeaderError | undefined {
    const named = name === '' ? 0 : /[^!#$%&'*+\-.^_`|~0-9A-Za-z]/.exec(name)?.index;
    if (named !== undefined) {
        return new HeaderError('name', named);
    }
    // The leftmost of a space or a tab first, a control character but a tab, or a space or a tab
    // last.
    const at = /^[ \t]|[\0-\x08\x0a-\x1f\x7f]|[ \t]$/.exec(value)?.index;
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
