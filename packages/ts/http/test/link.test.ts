// A response's links, as the Rust crate's own tests of them read them.
import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Link, LinkError, type LinkFault, linksLenientOf, linksOf } from '../src/index.ts';

function fault(text: string): LinkFault | undefined {
    try {
        Link.parse(text);
        return undefined;
    } catch (refused) {
        if (refused instanceof LinkError) {
            return refused.kind;
        }
        throw refused;
    }
}

test('a link is its target, its relations and its parameters', () => {
    const [first, second] = Link.parse(
        '<a?x=1>; rel="next prev"; REL=last; Anchor=b; title="t", <c>',
    );
    expect(first?.target().expose()).toBe('a?x=1');
    expect(first?.target().redacted()).toBe('[REDACTED]');
    expect(inspect(first?.target())).toBe('[REDACTED]');
    expect(first?.relations()).toEqual(['next', 'prev']);
    expect(first?.is('NEXT')).toBe(true);
    expect(first?.is('last')).toBe(false);
    expect(first?.parameter('Rel')?.expose()).toBe('next prev');
    expect(first?.parameter('anchor')?.expose()).toBe('b');
    expect(first?.parameter('anchor')?.redacted()).toBe('[REDACTED]');
    expect(first?.parameter('title')?.redacted()).toBe('t');
    expect(first?.parameter('type')).toBeUndefined();
    expect(first?.parameters().map(([name]) => name)).toEqual(['rel', 'rel', 'anchor', 'title']);
    expect(second?.relations()).toEqual([]);
});

test('each fault is named and says nothing of the field', () => {
    expect(fault(`<${'a'.repeat(Link.MOST_BYTES)}>`)).toBe('too_long');
    expect(fault(`<${'é'.repeat(Link.MOST_BYTES / 2)}>`)).toBe('too_long');
    expect(fault(Array.from({ length: Link.MOST_LINKS + 1 }, () => '<a>').join(','))).toBe(
        'too_many',
    );
    expect(fault(`<a>${'; x'.repeat(Link.MOST_PARAMETERS + 1)}`)).toBe('too_many');
    expect(fault('<a b>')).toBe('malformed');
    expect(fault('<a>; ="x"')).toBe('malformed');
    const refused = new LinkError('malformed');
    expect([refused.name, refused.message]).toEqual([
        'LinkError',
        'its links are not written as RFC 8288 says',
    ]);
    expect(new LinkError('too_long').message).toBe('its links are longer than are read');
    expect(new LinkError('too_many').message).toBe(
        'it has more links, or parameters on a link, than are read',
    );
});

test("a response's links are all its Link fields as one list", () => {
    const links = linksOf({
        status: 200,
        headers: [
            ['link', '<a>; rel=next'],
            ['Other', 'x'],
            ['LINK', '<b>'],
        ],
        body: '',
    });
    expect(links.map((link) => link.target().expose())).toEqual(['a', 'b']);
    expect(linksOf({ status: 200, headers: [], body: '' })).toEqual([]);
});

function lenient(text: string): string[] {
    return Link.parseLenient(text).map((link) => link.target().expose());
}

test('leniently a link that cannot be read is passed over and the rest are read', () => {
    const cases: [string, string[]][] = [
        // A target with a space in it, which strictly refuses the field.
        ['</a b>; rel=prev, </c>; rel=next', ['/c']],
        // Two links with no comma between them are one element.
        ['</a> </b>, </c>', ['/c']],
        ['</a>, nowhere, </c>', ['/a', '/c']],
        ['</a>; =x, </c>; rel=next', ['/c']],
        ['</a>; rel=next x, </c>', ['/c']],
        ['</a<b>; rel=next, </c>', ['/c']],
        // A comma in a target or a quoted string is a part of it.
        ['<a b,c>; rel=x, </d>', ['/d']],
        ['</a>; title="x, y" z, </d>', ['/d']],
        ['</a>; title="x\\", y" z, </d>', ['/d']],
        ['</a>; title="\u0001, y", </d>', ['/d']],
        // A target runs to its first `>`, and one left open to the end, all that follows it
        // passed over.
        ['</a, </b>, </c>', ['/c']],
        ['</a, </b, </c', []],
        ['</a>; title="x, </b>', []],
        ['</a>; title="x\\', []],
        ['</a>, </b', ['/a']],
        // A stray `>` outside a target is no part of one.
        ['</a>>, </c>', ['/c']],
        // A `<` opens a target only where a link starts, and a `"` a quoted string only where a
        // named parameter's value starts.
        ['</a>; rel=<x, </b>; rel=next', ['/b']],
        ['</a>; rel=ne"xt, </b>; rel=next', ['/b']],
        ['a<b, </c>; rel=next', ['/c']],
        ['</a>; =", </b>; rel=next', ['/b']],
        ['</a>; rel x=", </b>', ['/b']],
        ['</a> =", </b>', ['/b']],
        ['</a>; rel = \t"x, y" z, </b>', ['/b']],
        [' \t<a b, c>, </d>', ['/d']],
        ['', []],
        [' , ,</a>,', ['/a']],
        [`</a>${';x'.repeat(Link.MOST_PARAMETERS + 1)}, </b>`, ['/b']],
    ];
    for (const [text, read] of cases) {
        expect(lenient(text), text).toEqual(read);
    }
    const [last] = Link.parseLenient('</a b>, </c>; rel="next last"; title="the end"');
    expect(last?.is('last')).toBe(true);
    expect(last?.parameter('title')?.expose()).toBe('the end');
});

test('leniently only a link that can be read counts, and the bounds are the same', () => {
    const listed = Array<string>(Link.MOST_LINKS).fill('</a>').join(',');
    expect(lenient(`${listed},x`)).toHaveLength(Link.MOST_LINKS);
    expect(() => Link.parseLenient(`${listed},</b>`)).toThrow(LinkError);
    expect(fault(`${listed},x`)).toBe('too_many');
    expect(() => Link.parseLenient(`</a>${' '.repeat(Link.MOST_BYTES - 3)}`)).toThrow(
        'its links are longer than are read',
    );
});

test("leniently a response's Link fields are one list, each link that cannot be read passed over", () => {
    const response = {
        status: 200,
        headers: [
            ['Link', '</a b>; rel=prev, </c>; rel=next'],
            ['Link', 'nowhere'],
            ['link', '</d>; rel=last'],
        ] as [string, string][],
        body: '',
    };
    expect(linksLenientOf(response).map((link) => link.target().expose())).toEqual(['/c', '/d']);
    expect(() => linksOf(response)).toThrow(LinkError);
    expect(linksLenientOf({ status: 200, headers: [], body: '' })).toEqual([]);
});
