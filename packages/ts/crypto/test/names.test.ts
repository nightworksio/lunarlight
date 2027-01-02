import { type Bytes, joined, utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import {
    IA5_STRING,
    NULL,
    OCTET_STRING,
    SEQUENCE,
    SET,
    UTF8_STRING,
    explicit,
    implicit,
    write,
} from '../src/der.ts';
import { x509 } from '../src/index.ts';
import {
    AUTHORITY,
    COMMON_NAME,
    certificate,
    extension,
    key,
    name as commonName,
    oid,
    verify,
} from './certificates.ts';

const { Certificate, Check, MOST_NAMES, MOST_PARTS, NameConstraints, X509Error, alternativeNames } =
    x509;

const DNS = implicit(2);
const EMAIL = implicit(1);
const URI = implicit(6);
const ADDRESS = implicit(7);
const REGISTERED = implicit(8);
const OTHER = explicit(0);
const X400 = explicit(3);
const DIRECTORY = explicit(4);
const EDI_PARTY = explicit(5);

/** The tag of a `BMPString` and of a `T61String`, whose text is not read. */
const BMP = 30;
const T61 = 20;

/** What `read` throws, by its kind, or what it answers. */
function kindOf(read: () => unknown): unknown {
    try {
        return read();
    } catch (error) {
        if (error instanceof X509Error) {
            return error.kind;
        }
        throw error;
    }
}

/** The one name the general name `tag` around `body` reads as, or why it is not read. */
function one(tag: number, body: Bytes): unknown {
    return kindOf(() => alternativeNames(write(SEQUENCE, write(tag, body))));
}

const HOST = write(DNS, utf8('example.org'));
const TYPED = oid('1.2.3');

test('each kind of name is read as what it is', () => {
    const address = Uint8Array.of(192, 0, 2, 1);
    const six = new Uint8Array(16).fill(0x20);
    const value = write(UTF8_STRING, utf8('ann'));
    expect(one(EMAIL, utf8('ann@example.org'))).toEqual([
        { kind: 'email', text: 'ann@example.org' },
    ]);
    expect(one(DNS, utf8('*.example.org'))).toEqual([{ kind: 'dns', text: '*.example.org' }]);
    expect(one(URI, utf8('spiffe://example.org/db'))).toEqual([
        { kind: 'uri', text: 'spiffe://example.org/db' },
    ]);
    expect(one(ADDRESS, address)).toEqual([{ kind: 'address', octets: address }]);
    expect(one(ADDRESS, six)).toEqual([{ kind: 'address', octets: six }]);
    expect(one(REGISTERED, Uint8Array.of(0x2a, 3))).toEqual([
        { kind: 'registered', text: '1.2.3' },
    ]);
    expect(one(OTHER, joined([TYPED, write(explicit(0), value)]))).toEqual([
        { kind: 'other', oid: '1.2.3', value },
    ]);
    expect(one(X400, value)).toEqual([{ kind: 'x400', content: value }]);
    expect(one(EDI_PARTY, value)).toEqual([{ kind: 'edi_party', content: value }]);
    const [read] = alternativeNames(write(SEQUENCE, write(DIRECTORY, commonName('Ann'))));
    expect(read?.kind === 'directory' ? read.name.text(COMMON_NAME) : undefined).toBe('Ann');
});

test('a name not written as its kind is is refused and never passed over', () => {
    const pair = write(SET, write(SEQUENCE, oid(COMMON_NAME), write(UTF8_STRING, utf8('a'))));
    const parts = (count: number): Bytes =>
        write(SEQUENCE, ...Array.from({ length: count }, () => pair));
    const nothing = new Uint8Array();
    const held = write(explicit(0), write(NULL));
    const refused: readonly [number, Bytes][] = [
        // A tag of no kind, of another class, and of a kind written constructed where it is not, or
        // the other way about.
        [implicit(9), utf8('a')],
        [2, utf8('a')],
        [explicit(2), utf8('a')],
        [implicit(4), commonName('Ann')],
        [implicit(0), joined([TYPED, held])],
        // No character, one that is not visible, and one past ASCII.
        [DNS, nothing],
        [DNS, utf8('example.org\0.example.net')],
        [DNS, utf8('example .org')],
        [DNS, utf8('example.org\u007f')],
        [EMAIL, utf8('ann@café.example')],
        [URI, utf8('https://example.org/\n')],
        // An address of a length no address has.
        [ADDRESS, new Uint8Array(3)],
        [ADDRESS, new Uint8Array(8)],
        [ADDRESS, nothing],
        // An identifier that is none, and a type with no value, two, one that is no DER, or more
        // after it.
        [REGISTERED, Uint8Array.of(0x80)],
        [OTHER, TYPED],
        [OTHER, held],
        [OTHER, joined([TYPED, write(explicit(0))])],
        [OTHER, joined([TYPED, write(explicit(0), write(NULL), write(NULL))])],
        [OTHER, joined([TYPED, held, write(NULL)])],
        // A name of attributes that is none, that is followed by more, and that holds more than a
        // name is read with.
        [DIRECTORY, write(UTF8_STRING, utf8('Ann'))],
        [DIRECTORY, write(SEQUENCE, write(SET))],
        [DIRECTORY, joined([commonName('Ann'), commonName('Ann')])],
        [DIRECTORY, parts(MOST_PARTS + 1)],
    ];
    for (const [tag, body] of refused) {
        expect([tag, body, one(tag, body)]).toEqual([tag, body, 'unreadable_name']);
        // One name after a good one refuses them both.
        const list = write(SEQUENCE, HOST, write(tag, body));
        expect(kindOf(() => alternativeNames(list))).toBe('unreadable_name');
    }
    expect(one(DIRECTORY, parts(MOST_PARTS))).toHaveLength(1);
});

test('a list is one SEQUENCE of one to the most names', () => {
    const short = write(DNS, utf8('a'));
    for (const malformed of [
        new Uint8Array(),
        write(SEQUENCE),
        write(SET, short),
        joined([write(SEQUENCE, short), Uint8Array.of(0)]),
        write(SEQUENCE, Uint8Array.of(0x82, 5, 0x61)),
    ]) {
        expect(kindOf(() => alternativeNames(malformed))).toBe('malformed');
    }
    const list = (count: number): Bytes =>
        write(SEQUENCE, ...Array.from({ length: count }, () => short));
    expect(alternativeNames(list(MOST_NAMES))).toHaveLength(MOST_NAMES);
    expect(kindOf(() => alternativeNames(list(MOST_NAMES + 1)))).toBe('too_large');
});

test('the names read are copies of the bytes they were read from', () => {
    const value = write(
        SEQUENCE,
        write(ADDRESS, Uint8Array.of(1, 2, 3, 4)),
        write(OTHER, TYPED, write(explicit(0), write(OCTET_STRING, Uint8Array.of(9)))),
        write(X400, Uint8Array.of(9)),
        write(EDI_PARTY, Uint8Array.of(9)),
        write(DIRECTORY, commonName('Ann')),
    );
    const names = alternativeNames(value);
    const constraints = NameConstraints.read(
        write(SEQUENCE, write(explicit(0), write(SEQUENCE, write(ADDRESS, new Uint8Array(8))))),
    );
    value.fill(0);
    const [address, other, x400, party, directory] = names;
    expect(address).toEqual({ kind: 'address', octets: Uint8Array.of(1, 2, 3, 4) });
    expect(other).toMatchObject({ value: write(OCTET_STRING, Uint8Array.of(9)) });
    expect(x400).toMatchObject({ content: Uint8Array.of(9) });
    expect(party).toMatchObject({ content: Uint8Array.of(9) });
    const read = directory?.kind === 'directory' ? directory.name : undefined;
    expect(read?.der()).toEqual(commonName('Ann'));
    expect(read?.text(COMMON_NAME)).toBe('Ann');
    expect(read === undefined ? 'none' : constraints.refusal(read, names)).toBeUndefined();
});

/** One attribute of the type `typed` whose value is of the tag `tag`. */
function attribute(typed: string, text: string, tag: number = UTF8_STRING): Bytes {
    return write(SEQUENCE, oid(typed), write(tag, utf8(text)));
}

/** A name of the relative names `parts`, each its attributes. */
function named(...parts: readonly (readonly Bytes[])[]): Bytes {
    return write(SEQUENCE, ...parts.map((set) => write(SET, ...set)));
}

/** The constraints that permit the bases `permitted` and exclude `excluded`, as they are written. */
function written(permitted: readonly Bytes[], excluded: readonly Bytes[]): Bytes {
    const list = (number: number, bases: readonly Bytes[]): Bytes[] =>
        bases.length === 0
            ? []
            : [write(explicit(number), ...bases.map((base) => write(SEQUENCE, base)))];
    return write(SEQUENCE, ...list(0, permitted), ...list(1, excluded));
}

/** The subject whose name is `der`. */
function subjectOf(der: Bytes): x509.Name {
    const [read] = alternativeNames(write(SEQUENCE, write(DIRECTORY, der)));
    if (read?.kind !== 'directory') {
        throw new TypeError('the name written is one of attributes');
    }
    return read.name;
}

const NOBODY = subjectOf(write(SEQUENCE));

/** What holding the alternative names `names` to the constraints `value` answers. */
function held(value: Bytes, names: readonly Bytes[]): string | undefined {
    const read = alternativeNames(write(SEQUENCE, ...names));
    return NameConstraints.read(value).refusal(NOBODY, read);
}

/** Inside a subtree permitted or excluded, outside both, not compared, and in doubt. */
const IN = [undefined, 'outside_constraints'] as const;
const OUT = ['outside_constraints', undefined] as const;
const UNTOLD = ['uncompared_name', 'uncompared_name'] as const;
const DOUBTED = ['outside_constraints', 'outside_constraints'] as const;
type Answer = typeof IN | typeof OUT | typeof UNTOLD | typeof DOUBTED;

/** What a name answers to a base that is permitted, and to the same one excluded. */
function within(tag: number, base: Bytes, name: Bytes): readonly (string | undefined)[] {
    const [subtree, borne] = [write(tag, base), [write(tag, name)]];
    return [held(written([subtree], []), borne), held(written([], [subtree]), borne)];
}

/** Each of `cases`, a base, a name and the answer, held to `within`. */
function each(tag: number, cases: readonly (readonly [string, string, Answer])[]): void {
    for (const [base, name, answer] of cases) {
        const found = within(tag, utf8(base), utf8(name));
        expect([base, name, ...found]).toEqual([base, name, ...answer]);
    }
}

test('a name in DNS is within a name it is or is below', () => {
    each(DNS, [
        ['example.org', 'example.org', IN],
        ['example.org', 'EXAMPLE.Org', IN],
        ['example.org', 'a.b.example.org', IN],
        ['EXAMPLE.org', 'a.example.ORG', IN],
        ['example.org', '*.example.org', IN],
        ['example.org', 'badexample.org', OUT],
        ['example.org', 'example.org.example.net', OUT],
        ['example.org', 'org', OUT],
        ['example.org', 'a.example.net', OUT],
        ['.example.org', 'example.org', OUT],
        ['.example.org', 'a.example.org', IN],
        ['.example.org', '*.example.org', IN],
        ['.example.org', 'badexample.org', OUT],
        ['', 'example.org', IN],
        // A wildcard is not within one of the names it stands for, and is no way past that name's
        // exclusion.
        ['db.example.org', '*.example.org', DOUBTED],
        ['DB.example.org', '*.EXAMPLE.org', DOUBTED],
        ['a.db.example.org', '*.example.org', OUT],
        ['db.example.org', '*.example.net', OUT],
        ['b.example.org', 'a.example.org', OUT],
        ['localhost', '*.example.org', OUT],
        // What is no host's name is not compared.
        ['example.org', 'a.example.org.', UNTOLD],
        ['example.org', 'a..example.org', UNTOLD],
        ['example.org', 'f*.example.org', UNTOLD],
        ['', '192.0.2.1', UNTOLD],
    ]);
});

test('a mailbox is within itself, its host or the domain of its host', () => {
    each(EMAIL, [
        ['ann@example.org', 'ann@EXAMPLE.org', IN],
        ['ann@example.org', 'Ann@example.org', OUT],
        ['ann@example.org', 'ann@a.example.org', OUT],
        ['example.org', 'ann@example.org', IN],
        ['example.org', 'ann@a.example.org', OUT],
        ['.example.org', 'ann@a.example.org', IN],
        ['.example.org', 'ann@example.org', OUT],
        ['', 'ann@example.org', IN],
        ['example.org', '"ann"@example.org', UNTOLD],
        ['example.org', 'a@b@example.org', UNTOLD],
        ['example.org', 'a\\b@example.org', UNTOLD],
        ['example.org', '@example.org', UNTOLD],
        ['example.org', 'ann@example.org@', UNTOLD],
        ['example.org', 'example.org', UNTOLD],
        ['example.org', 'ann@example.org.', UNTOLD],
    ]);
});

test('a URI is within the host it names or the domain of its host', () => {
    each(URI, [
        ['example.org', 'https://example.org/a?b#c', IN],
        ['example.org', 'https://EXAMPLE.org', IN],
        ['example.org', 'https://example.org:8443/', IN],
        ['example.org', 'https://ann:pw@example.org:8443/', IN],
        ['example.org', 's3+x.y-z://example.org?a', IN],
        ['example.org', 'https://example.org#/x', IN],
        ['example.org', 'https://a.example.org/', OUT],
        ['.example.org', 'https://a.example.org/', IN],
        ['.example.org', 'https://example.org/', OUT],
        ['', 'https://example.net/', IN],
        ['example.org', 'https://example.net/@example.org', OUT],
        // No authority, no host's name in it, or two readings of it.
        ['example.org', 'urn:example:org', UNTOLD],
        ['example.org', 'https:///example.org', UNTOLD],
        ['example.org', '://example.org', UNTOLD],
        ['example.org', 'ht/tp://example.org', UNTOLD],
        ['example.org', 'https://192.0.2.1/', UNTOLD],
        ['example.org', 'https://[2001:db8::1]/', UNTOLD],
        ['example.org', 'https://example.org:80a/', UNTOLD],
        ['example.org', 'https://example.net\\@example.org/', UNTOLD],
        ['example.org', 'https://a@example.net@example.org/', UNTOLD],
    ]);
});

test('an address is within a network of its own family', () => {
    const network = (base: readonly number[], mask: readonly number[], name: Bytes): unknown =>
        within(ADDRESS, Uint8Array.of(...base, ...mask), name);
    // The bits of the base past its mask say nothing.
    for (const base of [
        [10, 1, 0, 0],
        [10, 1, 9, 9],
    ]) {
        expect(network(base, [255, 255, 0, 0], Uint8Array.of(10, 1, 2, 3))).toEqual(IN);
        expect(network(base, [255, 255, 0, 0], Uint8Array.of(10, 2, 2, 3))).toEqual(OUT);
    }
    expect(network([10, 0, 0, 0], [255, 0xf0, 0, 0], Uint8Array.of(10, 15, 0, 1))).toEqual(IN);
    expect(network([10, 0, 0, 0], [255, 0xf0, 0, 0], Uint8Array.of(10, 16, 0, 1))).toEqual(OUT);
    const every = [0, 0, 0, 0];
    expect(network(every, every, Uint8Array.of(192, 0, 2, 1))).toEqual(IN);
    expect(network(every, every, new Uint8Array(16))).toEqual(OUT);
    const whole = [255, 255, 255, 255];
    expect(network([192, 0, 2, 1], whole, Uint8Array.of(192, 0, 2, 1))).toEqual(IN);
    expect(network([192, 0, 2, 1], whole, Uint8Array.of(192, 0, 2, 0))).toEqual(OUT);
    const six = new Uint8Array(16).fill(0x20);
    const masked = Array.from({ length: 16 }, () => 255);
    expect(network([...six], masked, six)).toEqual(IN);
    expect(network([...six], masked, six.slice(0, 4))).toEqual(OUT);
});

test('a name of attributes is within one it starts with', () => {
    const [c, o] = ['2.5.4.6', '2.5.4.10'];
    const nl = attribute(c, 'NL');
    const acme = attribute(o, 'Acme Works');
    const db = attribute(COMMON_NAME, 'db');
    const base = named([nl], [acme]);
    const bmp = named([attribute(o, 'Acme', BMP)]);
    const school = named([attribute(o, 'École')]);
    const cases: readonly (readonly [Bytes, Bytes, Answer])[] = [
        [base, base, IN],
        [base, named([nl], [acme], [db]), IN],
        // The string type, the case and the count of spaces are no difference.
        [
            base,
            named([attribute(c, 'nl')], [attribute(o, ' ACME \t\n\f\r works ', IA5_STRING)]),
            IN,
        ],
        [base, named([nl]), OUT],
        [base, named([nl], [attribute(o, 'AcmeWorks')]), OUT],
        [base, named([nl], [attribute(COMMON_NAME, 'Acme Works')]), OUT],
        [base, named([acme], [nl]), OUT],
        // One relative name of two attributes is not two of one.
        [base, named([nl, acme]), OUT],
        [base, named([nl], [acme, db]), OUT],
        [named([nl], [acme, db]), base, OUT],
        [named([nl], [acme, db]), named([nl], [db, acme]), IN],
        // Text that is not read is within what it is written as alone, and no way past an exclusion.
        [base, named([nl], [attribute(o, 'Acme Works', BMP)]), DOUBTED],
        [bmp, bmp, IN],
        [bmp, named([attribute(o, 'Acme', T61)]), DOUBTED],
        [bmp, named([attribute(o, 'Acmo', BMP)]), DOUBTED],
        [bmp, named([attribute(COMMON_NAME, 'Acme', BMP)]), OUT],
        [write(SEQUENCE), base, IN],
        // Neither is another case of a letter beyond ASCII, or a spelling with one.
        [school, school, IN],
        [school, named([attribute(o, 'école')]), DOUBTED],
        [school, named([attribute(o, 'Acme')]), DOUBTED],
        [named([attribute(o, 'Acme')]), named([attribute(o, 'Acme\u200b')]), DOUBTED],
    ];
    for (const [at, [subtree, name, answer]] of cases.entries()) {
        expect([at, ...within(DIRECTORY, subtree, name)]).toEqual([at, ...answer]);
    }
});

test('a mailbox beyond ASCII is held by its host', () => {
    const other = (typed: string, value: Bytes): Bytes =>
        write(OTHER, oid(typed), write(explicit(0), value));
    const smtp = (text: string): Bytes =>
        other('1.3.6.1.5.5.7.8.9', write(UTF8_STRING, utf8(text)));
    for (const [base, name, answer] of [
        ['example.org', 'änn@example.org', IN],
        ['example.org', 'änn@EXAMPLE.org', IN],
        ['example.org', 'änn@a.example.org', OUT],
        ['.example.org', 'änn@a.example.org', IN],
        ['.example.org', 'änn@example.org', OUT],
        ['', 'änn@example.org', IN],
        // One mailbox is in ASCII, so none beyond it is that one.
        ['ann@example.org', 'änn@example.org', OUT],
        // A local part in ASCII, quotes, and a host that is not in it.
        ['example.org', 'ann@example.org', UNTOLD],
        ['example.org', '"änn"@example.org', UNTOLD],
        ['example.org', 'ä nn@example.org', UNTOLD],
        ['example.org', 'ä@b@example.org', UNTOLD],
        ['example.org', 'änn@bücher.example', UNTOLD],
        ['example.org', '@example.org', UNTOLD],
        ['example.org', 'änn', UNTOLD],
    ] as const) {
        const [subtree, borne] = [write(EMAIL, utf8(base)), [smtp(name)]];
        const found = [held(written([subtree], []), borne), held(written([], [subtree]), borne)];
        expect([base, name, ...found]).toEqual([base, name, ...answer]);
    }
    const onMail = written([write(EMAIL, utf8('example.org'))], []);
    // Neither UTF-8 nor another type of text is one.
    for (const value of [
        write(UTF8_STRING, joined([Uint8Array.of(0xff), utf8('@example.org')])),
        write(IA5_STRING, utf8('ä@example.org')),
    ]) {
        expect(held(onMail, [other('1.3.6.1.5.5.7.8.9', value)])).toBe('uncompared_name');
    }
    // Another type of name is none of a mailbox, and a mailbox is no host's.
    const elsewhere = other('1.2.3', write(UTF8_STRING, utf8('änn@example.net')));
    expect(held(onMail, [elsewhere])).toBeUndefined();
    expect(held(written([HOST], []), [smtp('änn@example.net')])).toBeUndefined();
    // A constraint on names of other types refuses it as it does each.
    expect(held(written([elsewhere], []), [smtp('änn@example.org')])).toBe('uncompared_name');
});

test('a kind that is not compared refuses every name of it alone', () => {
    for (const kind of [
        write(OTHER, TYPED, write(explicit(0), write(NULL))),
        write(X400),
        write(EDI_PARTY),
        write(REGISTERED, Uint8Array.of(0x2a)),
    ]) {
        for (const value of [written([kind], []), written([], [kind])]) {
            expect(held(value, [kind])).toBe('uncompared_name');
            expect(held(value, [HOST])).toBeUndefined();
        }
    }
});

test('a name is within one permitted subtree and no excluded one', () => {
    const dns = (name: string): Bytes => write(DNS, utf8(name));
    const value = written(
        [dns('example.org'), dns('example.net'), dns('example.com')],
        [dns('secret.example.org'), dns('other.example.org')],
    );
    const bears = (...names: readonly string[]): string | undefined => held(value, names.map(dns));
    for (const name of ['a.example.org', 'example.net', 'example.com']) {
        expect(bears(name)).toBeUndefined();
    }
    for (const name of ['secret.example.org', 'a.other.example.org', 'example.edu']) {
        expect(bears(name)).toBe('outside_constraints');
        // Any one name outside refuses the certificate.
        expect(bears('example.net', name)).toBe('outside_constraints');
    }
    // The first refusal in the order of the names is the one answered.
    expect(bears('example.org.', 'example.edu')).toBe('uncompared_name');
    expect(bears('example.edu', 'example.org.')).toBe('outside_constraints');
    // A kind nothing is said of is not constrained.
    expect(held(value, [write(ADDRESS, Uint8Array.of(192, 0, 2, 1))])).toBeUndefined();
});

test('the subject and the mail addresses in it are held too', () => {
    const acme = attribute('2.5.4.10', 'Acme');
    const onName = NameConstraints.read(written([write(DIRECTORY, named([acme]))], []));
    const other = subjectOf(named([attribute('2.5.4.10', 'Other')]));
    expect(onName.refusal(subjectOf(named([acme])), [])).toBeUndefined();
    expect(onName.refusal(other, [])).toBe('outside_constraints');
    // An empty subject is no name.
    expect(onName.refusal(NOBODY, [])).toBeUndefined();

    const onMail = NameConstraints.read(written([write(EMAIL, utf8('example.org'))], []));
    const mail = (text: string, tag: number): string | undefined =>
        onMail.refusal(
            subjectOf(named([acme], [attribute('1.2.840.113549.1.9.1', text, tag)])),
            [],
        );
    expect(mail('ann@example.org', IA5_STRING)).toBeUndefined();
    expect(mail('ann@example.net', IA5_STRING)).toBe('outside_constraints');
    expect(mail('a b@example.org', IA5_STRING)).toBe('uncompared_name');
    expect(mail('ann@example.org', BMP)).toBe('uncompared_name');
    // A mailbox beyond ASCII is written as a name of its own.
    expect(mail('änn@example.org', UTF8_STRING)).toBe('uncompared_name');
    expect(onMail.refusal(other, [])).toBeUndefined();
});

test('constraints written otherwise are refused', () => {
    const subtree = write(SEQUENCE, HOST);
    const [first, second] = [explicit(0), explicit(1)];
    const refused = [
        new Uint8Array(),
        write(SET, write(first, subtree)),
        // Neither list, an empty one, the two out of order, one twice, and more after them.
        write(SEQUENCE),
        write(SEQUENCE, write(first)),
        write(SEQUENCE, write(first, subtree), write(second)),
        write(SEQUENCE, write(second, subtree), write(first, subtree)),
        write(SEQUENCE, write(first, subtree), write(first, subtree)),
        write(SEQUENCE, write(first, subtree), write(NULL)),
        // A subtree that is none, of no base, and of a minimum or a maximum.
        write(SEQUENCE, write(first, HOST)),
        write(SEQUENCE, write(first, write(SEQUENCE))),
        write(SEQUENCE, write(first, write(SEQUENCE, HOST, write(implicit(0), Uint8Array.of(0))))),
        write(SEQUENCE, write(first, write(SEQUENCE, HOST, write(implicit(1), Uint8Array.of(1))))),
    ];
    const bases: readonly [number, Bytes][] = [
        [implicit(9), utf8('a')],
        [2, utf8('a')],
        [explicit(2), utf8('example.org')],
        [DNS, utf8('.')],
        [DNS, utf8('..example.org')],
        [DNS, utf8('*.example.org')],
        [DNS, utf8('example.org.')],
        [DNS, Uint8Array.of(0xff)],
        [DNS, utf8('ann@example.org')],
        [EMAIL, utf8('@example.org')],
        [EMAIL, utf8('ann@.example.org')],
        [URI, utf8('https://example.org')],
        [ADDRESS, new Uint8Array(4)],
        [ADDRESS, new Uint8Array(16)],
        [ADDRESS, Uint8Array.of(10, 0, 0, 0, 0xff, 0, 0xff, 0)],
        [ADDRESS, Uint8Array.of(10, 0, 0, 0, 0xf5, 0, 0, 0)],
        [ADDRESS, Uint8Array.of(10, 0, 0, 0, 0xff, 1, 0, 0)],
        [DIRECTORY, write(UTF8_STRING, utf8('Acme'))],
    ];
    for (const value of [
        ...refused,
        ...bases.map(([tag, body]) => written([write(tag, body)], [])),
    ]) {
        expect([value, kindOf(() => NameConstraints.read(value))]).toEqual([
            value,
            'unreadable_constraints',
        ]);
    }
    const list = (count: number): Bytes =>
        written(
            Array.from({ length: count }, () => write(DNS, utf8('a'))),
            [],
        );
    expect(NameConstraints.read(list(MOST_NAMES))).toBeInstanceOf(NameConstraints);
    expect(kindOf(() => NameConstraints.read(list(MOST_NAMES + 1)))).toBe('unreadable_constraints');
});

const MOMENT = new Date('2027-01-15T08:00:00Z');

/** The constraints that permit the host `permitted`, and the names of the host `name`. */
const permitting = (permitted: string): Bytes =>
    extension('2.5.29.30', written([write(DNS, utf8(permitted))], []));
const madeOutTo = (name: string): Bytes =>
    extension('2.5.29.17', write(SEQUENCE, write(DNS, utf8(name))));

/** The certificate named `subject` of the key `own`, issued by `issuer` of the key `by`. */
function issued(
    subject: string,
    own: number,
    issuer: string,
    by: number,
    ...extensions: readonly Bytes[]
): x509.Certificate {
    return Certificate.read(certificate(subject, key(own), issuer, key(by), extensions));
}

/** Why `chain` does not vouch for its key to `roots`, or nothing where it does. */
async function refusal(
    chain: readonly x509.Certificate[],
    ...roots: readonly x509.Certificate[]
): Promise<string | undefined> {
    try {
        await new Check(roots, MOMENT).verify(verify, chain);
    } catch (error) {
        return error instanceof x509.ChainError ? error.kind : 'thrown';
    }
    return undefined;
}

const ROOT = issued('Root', 1, 'Root', 1, AUTHORITY);

test('each authority holds what is below it to its names', async () => {
    const upper = issued('Upper', 2, 'Root', 1, AUTHORITY, permitting('example.org'));
    const own = (name: string, issuer: string, by: number): x509.Certificate =>
        issued('own', 9, issuer, by, madeOutTo(name));
    expect(await refusal([own('db.example.org', 'Upper', 2), upper], ROOT)).toBeUndefined();
    expect(await refusal([own('db.example.net', 'Upper', 2), upper], ROOT)).toBe(
        'outside_constraints',
    );
    expect(await refusal([own('db.example.org.', 'Upper', 2), upper], ROOT)).toBe(
        'uncompared_name',
    );

    // The key's own certificate is held to an authority two above it, and so is the authority
    // between them.
    const through = (
        lower: x509.Certificate,
        name: string,
        issuer = 'Lower',
    ): Promise<string | undefined> => refusal([own(name, issuer, 3), lower, upper], ROOT);
    const lower = issued('Lower', 3, 'Upper', 2, AUTHORITY, madeOutTo('ca.example.org'));
    expect(await through(lower, 'a.example.org')).toBeUndefined();
    expect(await through(lower, 'a.example.net')).toBe('outside_constraints');
    const stray = issued('Lower', 3, 'Upper', 2, AUTHORITY, madeOutTo('ca.example.net'));
    expect(await through(stray, 'a.example.org')).toBe('outside_constraints');
    // Issued under its own name, the same authority is not asked, and the key's own is.
    const renewed = issued('Upper', 3, 'Upper', 2, AUTHORITY, madeOutTo('ca.example.net'));
    expect(await through(renewed, 'a.example.org', 'Upper')).toBeUndefined();
    const itself = issued('Upper', 4, 'Upper', 2, madeOutTo('a.example.net'));
    expect(await refusal([itself, upper], ROOT)).toBe('outside_constraints');
    // An authority's own names are not held to its own constraints.
    const apart = issued(
        'Upper',
        2,
        'Root',
        1,
        AUTHORITY,
        permitting('example.org'),
        madeOutTo('ca.example.net'),
    );
    expect(await refusal([own('a.example.org', 'Upper', 2), apart], ROOT)).toBeUndefined();
});

test('a root holds what is below it to its names, and another issue of it may not', async () => {
    const narrow = issued('Root', 1, 'Root', 1, AUTHORITY, permitting('example.org'));
    const unread = issued('Root', 1, 'Root', 1, AUTHORITY, extension('2.5.29.30', write(SEQUENCE)));
    const own = issued('own', 9, 'Root', 1, madeOutTo('a.example.net'));
    expect(await refusal([own], narrow)).toBe('outside_constraints');
    expect(await refusal([own], narrow, ROOT)).toBeUndefined();
    expect(await refusal([own], unread)).toBe('unreadable_constraints');
    // The last root of its name to refuse it says why.
    expect(await refusal([own], narrow, unread)).toBe('unreadable_constraints');
    expect(await refusal([own], unread, narrow)).toBe('outside_constraints');
    const nameless = issued('own', 9, 'Root', 1, extension('2.5.29.17', write(SEQUENCE)));
    expect(await refusal([nameless], narrow)).toBe('uncompared_name');
    expect(await refusal([nameless], ROOT)).toBeUndefined();
});

test('a certificate answers its names and its constraints, and neither where it has none', () => {
    const plain = issued('own', 9, 'Root', 1);
    expect(plain.alternativeNames()).toEqual([]);
    expect(plain.nameConstraints()).toBeUndefined();
    const bears = issued('own', 9, 'Root', 1, madeOutTo('example.org'), permitting('example.org'));
    expect(bears.alternativeNames()).toEqual([{ kind: 'dns', text: 'example.org' }]);
    expect(bears.nameConstraints()?.refusal(NOBODY, bears.alternativeNames())).toBeUndefined();
    const parts = bears.subject().relative();
    expect(parts.map((set) => set.map((each) => each.text()))).toEqual([['own']]);
});
