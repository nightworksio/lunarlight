// Whether a text is a reference as RFC 3986 writes one, as RFC 3987 widens it to any script, or a
// template as RFC 6570 writes one, as the Rust crate `lunarlight-http` tells each. A reference is
// split into its five parts as `split` splits any text (RFC 3986, appendix B), and each part is
// then held to its grammar. A reader of a stranger's document, as the schema's formats and an
// event's `source` and `dataschema` are, asks here, so every package takes the same texts.

import { lower } from '@nightworksio/lunarlight-shared';
import { Address } from '@nightworksio/lunarlight-ip';

import { split } from './reference.ts';

/** Which of the four a reference is read as. */
type Form = 'uri' | 'uri-reference' | 'iri' | 'iri-reference';

/** Whether `text` is a URI: a reference with a scheme, each part of it in the grammar of RFC 3986. */
export function isUri(text: string): boolean {
    return reference(text, 'uri');
}

/**
 * Whether `text` is a URI reference: a URI, or a reference relative to one, the empty text among
 * them, by the grammar of RFC 3986.
 */
export function isUriReference(text: string): boolean {
    return reference(text, 'uri-reference');
}

/** Whether `text` is an IRI: a URI whose parts may hold the characters of any script RFC 3987 takes. */
export function isIri(text: string): boolean {
    return reference(text, 'iri');
}

/** Whether `text` is an IRI reference: an IRI, or a reference relative to one, by RFC 3987. */
export function isIriReference(text: string): boolean {
    return reference(text, 'iri-reference');
}

/** Whether `text` is a reference of `form`. */
function reference(text: string, form: Form): boolean {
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
    // scheme. `split` reads any such segment with a character before its `:` as a scheme, and a
    // path after an authority starts with `/`, so the one left is a path that starts with `:`.
    if (parts.scheme === undefined && parts.path.startsWith(':')) {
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
    const [user, rest] =
        at < 0 ? [undefined, authority] : [authority.slice(0, at), authority.slice(at + 1)];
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
    const parts = rest.slice(1).split(']');
    if (parts.length !== 2 || !ipLiteral(String(parts[0]))) {
        return undefined;
    }
    const after = String(parts[1]);
    if (after === '') {
        return ['', undefined];
    }
    return after.startsWith(':') ? ['', after.slice(1)] : undefined;
}

/** `IP-literal`: an IPv6 address, or `v`, a version in hexadecimal, `.` and what it writes. */
function ipLiteral(inside: string): boolean {
    if (lower(inside.slice(0, 1)) === 'v') {
        return /^[vV][0-9A-Fa-f]+\.[A-Za-z0-9\-._~!$&'()*+,;=:]+$/u.test(inside);
    }
    try {
        return Address.read(inside).version() === 6;
    } catch {
        return false;
    }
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
    // How many hexadecimal digits the last `%` still asks for.
    let owed = 0;
    for (const character of text) {
        if (owed > 0) {
            if (!/[0-9A-Fa-f]/u.test(character)) {
                return false;
            }
            owed -= 1;
        } else if (character === '%') {
            owed = 2;
        } else if (!taken(character)) {
            return false;
        }
    }
    return owed === 0;
}

/**
 * `unreserved`, and `iunreserved` where `international`. Here and below, `character` is one
 * character, so a class needs no anchors.
 */
function unreserved(character: string, international: boolean): boolean {
    return /[A-Za-z0-9\-._~]/u.test(character) || (international && isUcschar(character));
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
 * Whether `text` is a URI Template (RFC 6570, section 2): literals, and expressions in braces, each
 * an operator where it has one and variables parted by commas, each a name and a prefix length or
 * `*`.
 */
export function isUriTemplate(text: string): boolean {
    // Neither a literal nor an expression holds a brace, so each piece after a `{` is an
    // expression, its one `}`, and the literal after it.
    const [first, ...pieces] = text.split('{');
    return (
        literals(String(first)) &&
        pieces.every((piece) => {
            const [expression, ...after] = piece.split('}');
            return (
                after.length === 1 && expressionOf(String(expression)) && literals(String(after[0]))
            );
        })
    );
}

/**
 * What a template takes outside an expression: printable ASCII but a space, a quote of either
 * kind, `<`, `>`, a backslash, `^`, a backtick, `{`, `|` and `}`; a `%` and two hexadecimal digits;
 * and `ucschar` and `iprivate`.
 */
function literals(literal: string): boolean {
    return each(literal, (character) =>
        /[!-~]/u.test(character)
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
    const [head, length, ...more] = spec.split(':');
    if (more.length > 0 || (length !== undefined && !/^[1-9]\d{0,3}$/u.test(length))) {
        return false;
    }
    const written = String(head);
    const name = length === undefined && written.endsWith('*') ? written.slice(0, -1) : written;
    return name
        .split('.')
        .every((part) => part !== '' && each(part, (character) => /\w/u.test(character)));
}
