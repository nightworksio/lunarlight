// A header held to what can be written as one header, as the Rust crate's `Headers` holds one: a
// name that is a token of RFC 9110 and a value that is a field-value of it in ASCII. A client that
// writes a line end as it is would end the header there and read the rest, which may be what a
// caller was sent, as a header of its own or as a request of its own; and the clients part on the
// rest of what such a value refuses, one refusing a control byte that another sends, trimming a
// space at an end that another keeps, or sending a character past ASCII as its UTF-8 where another
// sends one byte of it, so the same request would go out as different bytes. So one is refused
// here, where it is given, and a request carrying one is not sent.

import { RefusedAt, utf8 } from '@nightworksio/lunarlight-bytes';

import type { HttpRequest } from './flow.ts';

/** What makes a header one that cannot be written as one header, by its name in every language. */
export type HeaderKind = 'name' | 'value';

const SAYS: Readonly<Record<HeaderKind, string>> = {
    name: "a header's name is a token of RFC 9110",
    value: "a header's value is ASCII, with no control byte but a tab and no white space at either end",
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
 * crate's `Headers::unwritable` says: the rule every header is held to, for whatever else writes
 * one.
 *
 * The name is a token of RFC 9110 (section 5.6.2). The value is a field-value of it (section 5.5)
 * in ASCII: no control character but a tab, no space or tab at either end, and no character past
 * ASCII. A carriage return, a line feed or a NUL may end the header in a client that writes it as
 * it is; another control character is refused by one client and sent by another; a space at an end
 * is trimmed by one and kept by another; and a character past ASCII is sent as its UTF-8 by one, as
 * one byte of Latin-1 by another, and refused by a third. So a value past ASCII is encoded first,
 * as the header's own grammar says it is, by whoever writes it. The name is read first, and the
 * fault is at the first character that breaks the rule. Every character before a fault is one
 * byte, so its place is its byte.
 */
export function unwritable(name: string, value: string): HeaderError | undefined {
    // The leftmost of a space or a tab first, a character that is neither printable ASCII nor a
    // space or a tab, or a space or a tab last.
    return faultOf(name, value, /(?:^[ \t])|[^\t\x20-\x7e]|(?:[ \t]$)/);
}

/**
 * Why `name: value` is no header of RFC 9110 at all, or nothing where it is one, as the Rust crate's
 * `Headers::malformed` says: the rule of {@link unwritable} without its bound to ASCII, for whatever
 * reads a header that was received, as a recording of a response is read.
 *
 * A character past ASCII is obs-text, which RFC 9110 lets a message carry and its recipient keep,
 * so a server may answer one and a recording of its answer hold it; no client here sends one. The
 * name is read first, and the fault is at the first character that breaks the rule, its place
 * counted in UTF-8.
 */
export function malformed(name: string, value: string): HeaderError | undefined {
    // The leftmost of a space or a tab first, a control character but a tab, or a space or a tab
    // last.
    return faultOf(name, value, /(?:^[ \t])|[\0-\x08\x0a-\x1f\x7f]|(?:[ \t]$)/);
}

/**
 * The first fault of the header `name: value`: a name that is no token, or the leftmost character of
 * the value `refused` finds.
 */
function faultOf(name: string, value: string, refused: RegExp): HeaderError | undefined {
    const named = name === '' ? 0 : /[^!#$%&'*+\-.^_`|~0-9A-Za-z]/.exec(name)?.index;
    if (named !== undefined) {
        return new HeaderError('name', named);
    }
    const at = refused.exec(value)?.index;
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
