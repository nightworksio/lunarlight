// `uri`, `uri-reference`, `iri`, `iri-reference` and `uri-template`: a reference as RFC 3986
// writes one, as RFC 3987 widens it to any script, and a template as RFC 6570 writes one, as the
// Rust crate reads each. A reference is split into its five parts as `http` splits any text (RFC
// 3986, appendix B), and each part is then held to its grammar.

import { split } from '@nightworksio/lunarlight-http';
import { Address } from '@nightworksio/lunarlight-ip';

/** Which of the four a reference is read as. */
export type Form = 'uri' | 'uri-reference' | 'iri' | 'iri-reference';

/** Whether `text` is an IPv6 address, as `ip` reads one. */
export function ipv6(text: string): boolean {
    return version(text) === 6;
}

/** Whether `text` is an IPv4 address, as `ip` reads one. */
export function ipv4(text: string): boolean {
    return version(text) === 4;
}

/** The version of the address `text` is, or nothing where it is none. */
function version(text: string): 4 | 6 | undefined {
    try {
        return Address.read(text).version();
    } catch {
        return undefined;
    }
}

/** Whether `text` is a reference of `form`. */
export function reference(text: string, form: Form): boolean {
    const parts = split(text);
    const international = form === 'iri' || form === 'iri-reference';
    if (parts.scheme !== undefined) {
        if (!/^[A-Za-z][A-Za-z0-9+.-]*$/u.test(parts.scheme)) {
            return false;
        }
    } else if (form === 'uri' || form === 'iri') {
        return false;
    }
    if (parts.authority !== undefined && !authorityOf(parts.authority, international)) {
        return false;
    }
    // A relative reference's first segment holds no `:`, which would make what is before it a
    // scheme.
    if (
        parts.scheme === undefined &&
        parts.authority === undefined &&
        /^[^/]*:/u.test(parts.path)
    ) {
        return false;
    }
    return (
        parts.path.split('/').every((segment) => characters(segment, ':@', international, false)) &&
        (parts.query === undefined ||
            characters(parts.query, ':@/?', international, international)) &&
        (parts.fragment === undefined || characters(parts.fragment, ':@/?', international, false))
    );
}

/** `authority`: a user, `@`, a host and a port, the user and the port each where it is written. */
function authorityOf(authority: string, international: boolean): boolean {
    const at = authority.indexOf('@');
    const user = at < 0 ? undefined : authority.slice(0, at);
    const rest = at < 0 ? authority : authority.slice(at + 1);
    if (user !== undefined && !characters(user, ':', international, false)) {
        return false;
    }
    const split = hostAndPort(rest);
    return (
        split !== undefined &&
        characters(split[0], '', international, false) &&
        (split[1] === undefined || /^\d*$/u.test(split[1]))
    );
}

/**
 * The host of `rest` and its port where one is written, or `undefined` where a bracketed literal is
 * none or is followed by something other than a port. A bracketed literal's host is read here, so
 * the host it answers is empty.
 */
function hostAndPort(rest: string): readonly [string, string | undefined] | undefined {
    if (!rest.startsWith('[')) {
        const colon = rest.indexOf(':');
        return colon < 0 ? [rest, undefined] : [rest.slice(0, colon), rest.slice(colon + 1)];
    }
    const end = rest.indexOf(']');
    if (end < 0 || !ipLiteral(rest.slice(1, end))) {
        return undefined;
    }
    const after = rest.slice(end + 1);
    if (after === '') {
        return ['', undefined];
    }
    return after.startsWith(':') ? ['', after.slice(1)] : undefined;
}

/** `IP-literal`: an IPv6 address, or `v`, a version in hexadecimal, `.` and what it writes. */
function ipLiteral(inside: string): boolean {
    if (/^[vV]/u.test(inside)) {
        return /^[vV][0-9A-Fa-f]+\.[A-Za-z0-9\-._~!$&'()*+,;=:]+$/u.test(inside);
    }
    return ipv6(inside);
}

/**
 * Whether every character of `part` is unreserved, a sub-delimiter, one of `more`, or a `%` and two
 * hexadecimal digits. With `international`, RFC 3987's `ucschar` is unreserved, and with `private`
 * its `iprivate` is taken too, as a query takes it.
 */
function characters(
    part: string,
    more: string,
    international: boolean,
    private_: boolean,
): boolean {
    return each(
        part,
        (character) =>
            unreserved(character, international) ||
            "!$&'()*+,;=".includes(character) ||
            more.includes(character) ||
            (private_ && isPrivate(character)),
    );
}

/** Whether every character of `text` is `taken`, or a `%` and two hexadecimal digits. */
function each(text: string, taken: (character: string) => boolean): boolean {
    const all = Array.from(text);
    for (let at = 0; at < all.length; at += 1) {
        const character = String(all[at]);
        if (character === '%') {
            if (
                !/^[0-9A-Fa-f]$/u.test(all[at + 1] ?? '') ||
                !/^[0-9A-Fa-f]$/u.test(all[at + 2] ?? '')
            ) {
                return false;
            }
            at += 2;
        } else if (!taken(character)) {
            return false;
        }
    }
    return true;
}

/** `unreserved`, and `iunreserved` where `international`. */
function unreserved(character: string, international: boolean): boolean {
    return /^[A-Za-z0-9\-._~]$/u.test(character) || (international && isUcschar(character));
}

/** RFC 3987's `ucschar`: past ASCII, and no control, surrogate, private use or noncharacter. */
function isUcschar(character: string): boolean {
    const point = Number(character.codePointAt(0));
    return (
        (point >= 0xa0 && point <= 0xd7ff) ||
        (point >= 0xf900 && point <= 0xfdcf) ||
        (point >= 0xfdf0 && point <= 0xffef) ||
        (point >= 0x1_00_00 && point < 0xe_00_00 && (point & 0xffff) < 0xfffe) ||
        (point >= 0xe_10_00 && point <= 0xe_ff_fd)
    );
}

/** RFC 3987's `iprivate`, which a query takes: the private use areas. */
function isPrivate(character: string): boolean {
    const point = Number(character.codePointAt(0));
    return (
        (point >= 0xe000 && point <= 0xf8ff) ||
        (point >= 0xf_00_00 && point <= 0xf_ff_fd) ||
        (point >= 0x10_00_00 && point <= 0x10_ff_fd)
    );
}

/**
 * `uri-template` (RFC 6570, section 2): literals, and expressions in braces, each an operator where
 * it has one and variables parted by commas, each a name and a prefix length or `*`.
 */
export function template(text: string): boolean {
    let rest = text;
    while (rest !== '') {
        if (rest.startsWith('{')) {
            const end = rest.indexOf('}');
            if (end < 0 || !expressionOf(rest.slice(1, end))) {
                return false;
            }
            rest = rest.slice(end + 1);
            continue;
        }
        const start = rest.indexOf('{');
        const literal = start < 0 ? rest : rest.slice(0, start);
        if (!literals(literal)) {
            return false;
        }
        rest = start < 0 ? '' : rest.slice(start);
    }
    return true;
}

/**
 * What a template takes outside an expression: printable ASCII but a space, a quote of either
 * kind, `<`, `>`, a backslash, `^`, a backtick, `{`, `|` and `}`; a `%` and two hexadecimal digits;
 * and `ucschar` and `iprivate`.
 */
function literals(literal: string): boolean {
    return each(literal, (character) =>
        /^[!-~]$/u.test(character)
            ? !`"'<>\\^\`{|}`.includes(character)
            : isUcschar(character) || isPrivate(character),
    );
}

/** An expression: an operator where it has one, then variables. */
function expressionOf(expression: string): boolean {
    const variables = /^[+#./;?&=,!@|]/u.test(expression) ? expression.slice(1) : expression;
    return variables.split(',').every(variable);
}

/** A `varspec`: a name, then `*` or `:` and a length from 1 to 9999. */
function variable(spec: string): boolean {
    const colon = spec.indexOf(':');
    let name = spec;
    if (colon >= 0) {
        name = spec.slice(0, colon);
        if (!/^[1-9]\d{0,3}$/u.test(spec.slice(colon + 1))) {
            return false;
        }
    } else if (spec.endsWith('*')) {
        name = spec.slice(0, -1);
    }
    return (
        name !== '' &&
        name
            .split('.')
            .every((part) => part !== '' && each(part, (character) => /^\w$/u.test(character)))
    );
}
