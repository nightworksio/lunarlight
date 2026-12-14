// A response's links, as the Rust crate's own tests of them read them.
import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import {
    Link,
    LinkError,
    type LinkFault,
    NextPageError,
    linksAsWrittenOf,
    linksLenientOf,
    linksOf,
    type NextPage,
    nextPageAsWrittenOf,
    nextPageOf,
} from '../src/index.ts';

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

function written(text: string): string[] {
    return Link.parseAsWritten(text).map((link) => link.targetUnchecked().expose());
}

test('as written a target is kept unchecked and what is no link passed over', () => {
    const cases: [string, string[]][] = [
        ['</a b>; rel=next, </c>', ['/a b', '/c']],
        ['<a<b>, <\u0001>, <>', ['a<b', '\u0001', '']],
        // A comma in a target is a part of it, as in every reading.
        ['<a b,c>; rel=x, </d>', ['a b,c', '/d']],
        ['</a, </b>, </c>', ['/a, </b', '/c']],
        // What is not `<target>` and its parameters is passed over.
        ['nowhere, </a> </b>, </c>; =x, </d>; rel=next x, </e>', ['/e']],
        // A target is read only where its element starts, not at a `<` further on.
        ['aaaaa<;x=">"', []],
        ['</a>; rel=<x, </b>; rel=ne"xt, </c>', ['/c']],
        ['</a>; title="x, y" z, </d>', ['/d']],
        ['</a>; title="\u0001", </d>', ['/d']],
        ['</a, </b, </c', []],
        ['</a>; title="x\\', []],
        ['</a>, </b', ['/a']],
        ['', []],
        [' , ,</a>,', ['/a']],
        [`</a>${';x'.repeat(Link.MOST_PARAMETERS + 1)}, </b>`, ['/b']],
    ];
    for (const [text, read] of cases) {
        expect(written(text), text).toEqual(read);
    }
});

test("as written a link's parameters and relations are read as any link's", () => {
    const [link] = Link.parseAsWritten(
        '</a b>; REL="Next  last"; rel=prev; Title="the \\"end\\""; anchor=x',
    );
    expect(link?.relations()).toEqual(['Next', 'last']);
    expect(link?.is('next')).toBe(true);
    expect(link?.is('LAST')).toBe(true);
    expect(link?.is('prev')).toBe(false);
    expect(link?.parameter('TITLE')?.expose()).toBe('the "end"');
    expect(link?.parameters().map(([name]) => name)).toEqual(['rel', 'rel', 'title', 'anchor']);
    expect(link?.targetUnchecked().redacted()).toBe('[REDACTED]');
    expect(inspect(link?.targetUnchecked())).toBe('[REDACTED]');
    expect(link?.parameter('anchor')?.redacted()).toBe('[REDACTED]');
});

test('as written the bounds are the same', () => {
    const listed = Array<string>(Link.MOST_LINKS).fill('<a b>').join(',');
    expect(written(`${listed},x`)).toHaveLength(Link.MOST_LINKS);
    expect(() => Link.parseAsWritten(`${listed},<b>`)).toThrow(LinkError);
    expect(() => Link.parseAsWritten(`</a>${' '.repeat(Link.MOST_BYTES - 3)}`)).toThrow(
        'its links are longer than are read',
    );
});

test("as written a response's Link fields are one list, each target unchecked", () => {
    const response = {
        status: 200,
        headers: [
            ['Link', '</a b>; rel=prev, nowhere, </c>; rel=next'],
            ['link', '</d>; rel=last'],
        ] as [string, string][],
        body: '',
    };
    const links = linksAsWrittenOf(response);
    expect(links.map((link) => link.targetUnchecked().expose())).toEqual(['/a b', '/c', '/d']);
    expect(links[2]?.is('last')).toBe(true);
    expect(linksAsWrittenOf({ status: 200, headers: [], body: '' })).toEqual([]);
    const half = Array<string>(Link.MOST_LINKS / 2)
        .fill('< >')
        .join(',');
    const counted = (extra: string): number =>
        linksAsWrittenOf({
            status: 200,
            headers: [
                ['Link', half],
                ['Link', `${half}${extra}`],
            ],
            body: '',
        }).length;
    expect(counted(',x')).toBe(Link.MOST_LINKS);
    expect(() => counted(',< >')).toThrow(LinkError);
});

test('the next page is resolved against the page and held to its origin', () => {
    const page = 'https://r.example/v2/a/tags/list?n=2';
    const next = (link: string): string | undefined =>
        nextPageOf({ status: 200, headers: [['Link', link]], body: '' }, page)?.expose();
    expect(next('<?n=2&last=b>; rel=next')).toBe('https://r.example/v2/a/tags/list?n=2&last=b');
    expect(next('</v2/a/%2e%2e/b>; rel=NEXT')).toBe('https://r.example/v2/a/%2e%2e/b');
    expect(next('</a>; rel=prev')).toBeUndefined();
    const signed = nextPageOf(
        { status: 200, headers: [['Link', '</x?sig=abc>; rel=next']], body: '' },
        page,
    );
    expect(signed?.redacted()).toBe('https://r.example[REDACTED:a URL the service led to]');
    expect(() => next('<https://elsewhere.example/x>; rel=next')).toThrow(
        expect.objectContaining({
            name: 'NextPageError',
            kind: 'elsewhere',
            origin: 'https://elsewhere.example',
            message: "the next page is at https://elsewhere.example, not at the page's origin",
        }),
    );
    expect(() => next('<ftp://r.example/x>; rel=next')).toThrow(
        expect.objectContaining({
            origin: undefined,
            message: "the next page is at no origin that is the page's",
        }),
    );
    // A login is sent on as a credential of its own.
    for (const login of ['<https://x:y@r.example/x>; rel=next', '<//x@r.example/x>; rel=next']) {
        expect(() => next(login), login).toThrow(expect.objectContaining({ origin: undefined }));
    }
    expect(() =>
        nextPageOf({ status: 200, headers: [['Link', '</x>; rel=next']], body: '' }, '/relative'),
    ).toThrow(NextPageError);
    expect(() => next('</a b>; rel=next')).toThrow(LinkError);
});

/** What a next page read as written came to: its URL, or why it is untaken and its target. */
function asWritten(field: string, page = 'https://r.example/v2/a/tags/list?n=2'): unknown {
    const next: NextPage | undefined = nextPageAsWrittenOf(
        { status: 200, headers: [['Link', field]], body: '' },
        page,
    );
    if (next?.next === 'untaken') {
        return { ...next.why, target: next.link.targetUnchecked().expose() };
    }
    return next?.url.expose();
}

test('the next page as written is followed as the strict one is, a part that is no link passed over', () => {
    expect(asWritten('<?n=2&last=b>; rel=next')).toBe(
        'https://r.example/v2/a/tags/list?n=2&last=b',
    );
    expect(asWritten('</v2/a/%2e%2e/b>; rel=NEXT')).toBe('https://r.example/v2/a/%2e%2e/b');
    expect(asWritten('</a b>; rel=prev, </b>; rel=next')).toBe('https://r.example/b');
    expect(asWritten('nowhere, </a>; =x, </b>; rel=next')).toBe('https://r.example/b');
    for (const none of ['</a>; rel=prev', '</a>', 'nowhere; rel=next', '</a>; rel=next; =x']) {
        expect(asWritten(none), none).toBeUndefined();
    }
    const signed = nextPageAsWrittenOf(
        { status: 200, headers: [['Link', '</x?sig=abc>; rel=next']], body: '' },
        'https://r.example/',
    );
    expect(signed?.next === 'at' && signed.url.redacted()).toBe(
        'https://r.example[REDACTED:a URL the service led to]',
    );
});

test('a next page as written it cannot take is handed back with why, unworded', () => {
    for (const [field, target] of [
        ['</a b>; rel=next', '/a b'],
        ['</a\tb>; rel=next', '/a\tb'],
        ['</a\u007fb>; rel=next', '/a\u007fb'],
        ['</a<b>; rel=next', '/a<b'],
        ['</a b>; rel=next, </b>; rel=next', '/a b'],
    ] as const) {
        expect(asWritten(field), field).toEqual({ kind: 'unreadable', target });
    }
    expect(asWritten('<https://elsewhere.example/x>; rel=next')).toEqual({
        kind: 'elsewhere',
        origin: 'https://elsewhere.example',
        target: 'https://elsewhere.example/x',
    });
    for (const nowhere of [
        '<ftp://r.example/x>; rel=next',
        '<https://x:y@r.example/x>; rel=next',
    ]) {
        expect(asWritten(nowhere), nowhere).toEqual(
            expect.objectContaining({ kind: 'elsewhere', origin: undefined }),
        );
    }
    expect(asWritten('</x>; rel=next', '/relative')).toEqual(
        expect.objectContaining({ kind: 'elsewhere', origin: undefined }),
    );
    const untaken = nextPageAsWrittenOf(
        { status: 200, headers: [['Link', '</a b?sig=abc>; rel=next']], body: '' },
        'https://r.example/',
    );
    expect(untaken?.next === 'untaken' && untaken.why).not.toBeInstanceOf(Error);
    expect(inspect(untaken)).not.toContain('sig=abc');
    expect(Object.isFrozen(untaken)).toBe(true);
});

test('a next page as written is refused only past the bounds', () => {
    const read =
        (field: string): unknown =>
        () =>
            nextPageAsWrittenOf(
                { status: 200, headers: [['Link', field]], body: '' },
                'https://r.example/',
            );
    expect(read(Array.from({ length: Link.MOST_LINKS + 1 }, () => '</a>').join(','))).toThrow(
        expect.objectContaining({ kind: 'too_many' }),
    );
    expect(read(`<${'a'.repeat(16 << 10)}>; rel=next`)).toThrow(
        expect.objectContaining({ kind: 'too_long' }),
    );
});

test('a link opens with its target after any space, and the target runs to its first `>`', () => {
    expect(Link.parse(' <https://a.example/>').map((link) => link.target().expose())).toEqual([
        'https://a.example/',
    ]);
    expect(Link.parseAsWritten('x<a>')).toEqual([]);
    expect(Link.parseAsWritten('<a')).toHaveLength(0);
    expect(fault('<https://a.example/')).toBe('malformed');
    expect(
        Link.parse('<https://a.example/a,>; rel=next').map((link) => link.target().expose()),
    ).toEqual(['https://a.example/a,']);
});

test('a quoted value keeps its commas and its escaped quotes, wherever it is not read as one', () => {
    const [titled] = Link.parse('<https://a.example/>; title="x\\", <b>"');
    expect(titled?.parameter('title')?.expose()).toBe('x", <b>');
    expect(
        Link.parseLenient(
            '<https://a.example/> x="b, <https://c.example/>, <https://d.example/>"',
        ).map((link) => link.target().expose()),
    ).toEqual(['https://c.example/']);
    expect(Link.parseLenient('<https://a.example/>; title="x\\')).toEqual([]);
});

test('a parameter that describes the link is shown, and any other held as a secret', () => {
    const shown = ['hreflang', 'media', 'rel', 'rev', 'title', 'title*', 'type'];
    const [link] = Link.parse(
        `<https://a.example/>; ${[...shown, 'anchor'].map((name) => `${name}=v`).join('; ')}`,
    );
    expect(shown.map((name) => String(link?.parameter(name)))).toEqual(shown.map(() => 'v'));
    expect(String(link?.parameter('anchor'))).toBe('[REDACTED]');
});
