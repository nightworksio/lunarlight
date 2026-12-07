// A response's links, as the Rust crate's own tests of them read them.
import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Link, LinkError, type LinkFault, linksOf } from '../src/index.ts';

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
