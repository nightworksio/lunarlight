// The hosts a secret is bound to, beyond what the vectors of `vectors/secret/bound/` hold: each
// fault and its byte, the order hosts are listed in, a binding narrowed and compared, what a
// secret keeps of its binding through each copy, and that nothing shown of any of it is a value.
import { format, inspect } from 'node:util';

import { expect, test } from 'vitest';

import { thrown } from '../../tools/thrown.ts';
import {
    Bound,
    BoundError,
    Carried,
    Host,
    HostError,
    Misdirected,
    Secret,
    SecretText,
} from '../src/index.ts';
import { sameBound } from '../src/bound.ts';
import { answer, places } from './answer.ts';
import { said } from './bound.ts';

const VALUE = 'specimen-value-1234';

/** The hosts of `bound`, as they are matched. */
function listed(bound: Bound | undefined): string[] | undefined {
    return bound?.hosts().map(String);
}

test('a host is read into the form it is matched in', () => {
    for (const [text, matched] of [
        ['api.example', 'api.example'],
        ['API.Example', 'api.example'],
        ['api.example.', 'api.example'],
        ['localhost', 'localhost'],
        ['xn--bcher-kva.example', 'xn--bcher-kva.example'],
        ['192.88.99.10', '192.88.99.10'],
        ['2000::7', '[2000::7]'],
        ['[2000::7]', '[2000::7]'],
        ['[2000:0:0:0:0:0:0:7]', '[2000::7]'],
        ['[2000::A]', '[2000::a]'],
    ] as const) {
        const host = Host.read(text);
        expect([String(host), host.toString(), JSON.stringify(host)], text).toEqual([
            matched,
            matched,
            JSON.stringify(matched),
        ]);
    }
});

test('what is no host is refused by its fault, at its byte', () => {
    for (const [text, kind, at] of [
        ['', 'empty', 0],
        ['a_b.example', 'character', 1],
        ['-a.example', 'hyphen', 0],
        ['a..b', 'empty_label', 2],
        ['*.api.example', 'character', 0],
        ['https://api.example', 'character', 5],
        ['api.example:443', 'character', 11],
        ['user@api.example', 'character', 4],
        ['2000::7]', 'character', 4],
        ['a'.repeat(254), 'too_long', 253],
        ['a'.repeat(64), 'label_too_long', 63],
        ['10.1', 'address', 0],
        ['api.0x7f', 'address', 0],
        ['0x7f000001', 'address', 0],
        ['[2000::7', 'address', 0],
        ['[192.88.99.10]', 'address', 0],
        ['[fe80::1%eth0]', 'address', 0],
        ['[]', 'address', 0],
        ['xn--a.example', 'unreached', 0],
    ] as const) {
        const refused = thrown(() => Host.read(text));
        expect(refused, text).toBeInstanceOf(HostError);
        const { kind: found, at: where, name } = refused as HostError;
        expect([found, where, name], text).toEqual([kind, at, 'HostError']);
    }
});

test('a fault is said in its own words, a name’s in the host name’s, and never with the text', () => {
    const messages = ['[2000::7', 'xn--a.example', 'user:hunter2@api.example'].map(
        (text) => (thrown(() => Host.read(text)) as Error).message,
    );
    expect(messages).toEqual([
        'the host is not written as an address is, at byte 0',
        'the host has an A-label no client reaches, at byte 0',
        'the host name holds a character other than a letter, digit, hyphen or dot, at byte 4',
    ]);
});

test('hosts are listed once each: names by their bytes, then addresses by their number', () => {
    const bound = Bound.of([
        '[2000::8]',
        '192.88.99.10',
        'cdn.example.',
        '9.0.0.1',
        '2000::7',
        'API.example',
        '10.0.0.1',
        'api.example',
        '9a.example',
        '[2000:0::7]',
    ]);
    expect(listed(bound)).toEqual([
        '9a.example',
        'api.example',
        'cdn.example',
        '9.0.0.1',
        '10.0.0.1',
        '192.88.99.10',
        '[2000::7]',
        '[2000::8]',
    ]);
    expect(listed(Bound.of([]))).toEqual([]);
    expect(listed(Bound.of(new Set(['b.example', 'a.example'])))).toEqual([
        'a.example',
        'b.example',
    ]);
    const sorted = ['[::1]', '10.0.0.1', 'a.example'].map((text) => Host.read(text));
    expect(sorted.sort((one, other) => Host.inOrder(one, other)).map(String)).toEqual([
        'a.example',
        '10.0.0.1',
        '[::1]',
    ]);
});

test('the hosts handed out are a copy, which changes nothing of the binding', () => {
    const bound = Bound.of(['api.example']);
    bound.hosts().pop();
    expect(listed(bound)).toEqual(['api.example']);
});

test('an entry that is no host is refused by its place, its fault and its byte, and never said', () => {
    const refused = thrown(() => Bound.of(['api.example', 'user:hunter2@evil.example']));
    expect(refused).toBeInstanceOf(BoundError);
    const error = refused as BoundError;
    expect([error.name, error.kind, error.place, error.reason, error.at]).toEqual([
        'BoundError',
        'not_a_host',
        2,
        'character',
        4,
    ]);
    expect(error.message).toBe(
        'host number 2 a secret is bound to is not a name or an address on its own: the host name holds a character other than a letter, digit, hyphen or dot, at byte 4',
    );
    expect(places(error)).toEqual({ place: 2, reason: 'character', at: 4 });
    expect(places(new Error('other'))).toEqual({});
    const first = thrown(() => Bound.of(['10.1', 'api.example'])) as BoundError;
    expect([first.place, first.reason, first.at, first.message]).toEqual([
        1,
        'address',
        0,
        'host number 1 a secret is bound to is not a name or an address on its own: the host is not written as an address is, at byte 0',
    ]);
    const shown = `${error.message} ${JSON.stringify(error)} ${inspect(error, { showHidden: true })}`;
    expect(shown).not.toContain('hunter2');
    expect(shown).not.toContain('evil');
});

test('a binding takes https alone until it is said to take plain http', () => {
    const bound = Bound.of(['api.example']);
    expect([bound.takesPlain(), bound.overPlain().takesPlain()]).toEqual([false, true]);
    expect(listed(bound.overPlain())).toEqual(['api.example']);
    expect(bound.takesPlain()).toBe(false);
    expect([
        bound.admits('api.example', true),
        bound.admits('api.example', false),
        bound.overPlain().admits('api.example', false),
        bound.overPlain().admits('api.example', true),
        bound.overPlain().admits('evil.example', false),
        bound.admits('evil.example', true),
        bound.admits(undefined, true),
        bound.admits('127.1', true),
        Bound.of([]).admits('api.example', true),
        Bound.of(['a.example', 'api.example']).admits('api.example', true),
        Bound.of(['[2000::7]']).admits('[2000:0:0:0:0:0:0:7]', true),
    ]).toEqual([true, false, true, true, false, false, false, false, false, true, true]);
});

test('a binding narrowed lets through what both do, and plain http where both take it', () => {
    const one = Bound.of(['a.example', 'b.example', 'c.example']);
    const other = Bound.of(['c.example', 'd.example', 'b.example']);
    expect(listed(one.narrowed(other))).toEqual(['b.example', 'c.example']);
    expect(listed(other.narrowed(one))).toEqual(['b.example', 'c.example']);
    expect(listed(one.narrowed(Bound.of([])))).toEqual([]);
    expect([
        one.narrowed(other).takesPlain(),
        one.overPlain().narrowed(other).takesPlain(),
        one.narrowed(other.overPlain()).takesPlain(),
        one.overPlain().narrowed(other.overPlain()).takesPlain(),
    ]).toEqual([false, false, false, true]);
});

test('two bindings are the same by their hosts and by whether they take plain http', () => {
    const bound = Bound.of(['a.b', 'c.d']);
    expect([
        bound.sameAs(Bound.of(['C.D.', 'a.b', 'a.b'])),
        bound.sameAs(Bound.of(['a.b'])),
        bound.sameAs(Bound.of(['a.bc.d'])),
        bound.sameAs(bound.overPlain()),
        bound.overPlain().sameAs(bound.overPlain()),
    ]).toEqual([true, false, false, false, true]);
    expect([
        sameBound(undefined, undefined),
        sameBound(bound, undefined),
        sameBound(undefined, bound),
        sameBound(bound, Bound.of(['a.b', 'c.d'])),
        sameBound(bound, Bound.of(['a.b'])),
    ]).toEqual([true, false, false, true, false]);
});

test('a binding is shown by its hosts and whether it takes plain http', () => {
    const bound = Bound.of(['B.example', '[2000::7]']);
    expect(JSON.stringify(bound)).toBe('{"hosts":["b.example","[2000::7]"],"plain":false}');
    expect(bound.overPlain().toJSON()).toEqual({ hosts: ['b.example', '[2000::7]'], plain: true });
});

test('a refusal says why in a sentence, with the host and the name of the secret', () => {
    const named = Secret.named('API_KEY', VALUE).onlyTo(['api.example']);
    const unnamed = Secret.of(VALUE).onlyTo(['api.example']);
    const refusals = [
        named.misdirected(undefined, true),
        named.misdirected('Evil.Example.', true),
        named.misdirected('api.example', false),
        unnamed.misdirected('a_b', true),
        unnamed.misdirected('evil.example', false),
        unnamed.misdirected('API.example', false),
    ];
    expect(refusals.map(said)).toEqual([
        ['hostless', 'API_KEY', undefined],
        ['unlisted', 'API_KEY', 'evil.example'],
        ['plain', 'API_KEY', 'api.example'],
        ['hostless', undefined, undefined],
        ['unlisted', undefined, 'evil.example'],
        ['plain', undefined, 'api.example'],
    ]);
    expect(refusals.map(String)).toEqual([
        'a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds, in the secret API_KEY',
        'a secret bound to hosts goes to no other, and evil.example is not one of them, in the secret API_KEY',
        'a secret bound to hosts goes over https alone, and the request to api.example is plain http, in the secret API_KEY',
        'a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds',
        'a secret bound to hosts goes to no other, and evil.example is not one of them',
        'a secret bound to hosts goes over https alone, and the request to api.example is plain http',
    ]);
    expect(refusals.every((refused) => refused instanceof Misdirected)).toBe(true);
    expect(named.misdirected('api.example', true)).toBeUndefined();
});

test('a secret bound to no hosts may go anywhere, and one bound to an empty list nowhere', () => {
    const secret = Secret.named('API_KEY', VALUE);
    expect(secret.bound).toBeUndefined();
    expect(secret.carried()).toBeUndefined();
    expect(secret.misdirected('evil.example', false)).toBeUndefined();
    expect(secret.misdirected(undefined, false)).toBeUndefined();
    const nowhere = secret.onlyTo([]);
    expect(listed(nowhere.bound)).toEqual([]);
    expect(said(nowhere.misdirected('api.example', true))).toEqual([
        'unlisted',
        'API_KEY',
        'api.example',
    ]);
});

test('binding a secret leaves the one it was made from, and keeps its name, value and expiry', () => {
    const at = new Date('2026-01-01T00:00:00Z');
    const secret = Secret.named('API_KEY', VALUE).withExpires(at);
    const bound = secret.onlyTo(['api.example']);
    expect(secret.bound).toBeUndefined();
    expect([bound.name, bound.expose(), bound.expires?.getTime()]).toEqual([
        'API_KEY',
        VALUE,
        at.getTime(),
    ]);
    expect(listed(bound.bound)).toEqual(['api.example']);
    expect(thrown(() => secret.onlyTo(['api.example', '*.example']))).toBeInstanceOf(BoundError);
});

test('a secret bound a second time is narrowed, and never widened', () => {
    const first = Secret.of(VALUE).boundTo(Bound.of(['a.example', 'b.example']).overPlain());
    const second = first.onlyTo(['b.example', 'c.example']);
    expect(listed(second.bound)).toEqual(['b.example']);
    expect(second.bound?.takesPlain()).toBe(false);
    expect(listed(first.bound)).toEqual(['a.example', 'b.example']);
    expect(said(second.misdirected('c.example', true))).toEqual([
        'unlisted',
        undefined,
        'c.example',
    ]);
    const plain = first.boundTo(Bound.of(['a.example']).overPlain());
    expect([listed(plain.bound), plain.bound?.takesPlain()]).toEqual([['a.example'], true]);
});

test('an expiry keeps the hosts, and what is derived keeps the name and the hosts and no expiry', () => {
    const at = new Date('2026-01-01T00:00:00Z');
    const bound = Secret.named('API_KEY', VALUE).onlyTo(['api.example']);
    const expiring = bound.withExpires(at);
    expect(listed(expiring.bound)).toEqual(['api.example']);
    const derived = expiring.derived('another-value');
    expect([derived.name, derived.expose(), derived.expires, listed(derived.bound)]).toEqual([
        'API_KEY',
        'another-value',
        undefined,
        ['api.example'],
    ]);
    const plain = Secret.of(VALUE).derived('x');
    expect([plain.name, plain.bound, plain.expose()]).toEqual([undefined, undefined, 'x']);
});

test('secrets are the same by the hosts they are bound to as well', () => {
    const secret = Secret.named('API_KEY', VALUE);
    const bound = secret.onlyTo(['api.example']);
    expect([
        bound.sameAs(secret.onlyTo(['API.example.'])),
        bound.sameAs(secret),
        secret.sameAs(bound),
        bound.sameAs(secret.onlyTo(['cdn.example'])),
        bound.sameAs(secret.boundTo(Bound.of(['api.example']).overPlain())),
        bound.sameAs(Secret.named('OTHER', VALUE).onlyTo(['api.example'])),
        bound.sameAs(Secret.named('API_KEY', 'other').onlyTo(['api.example'])),
    ]).toEqual([true, false, false, false, false, false, false]);
});

test('what a request keeps of a bound secret is its name and its hosts, and it judges as the secret does', () => {
    const secret = Secret.named('API_KEY', VALUE).onlyTo(['api.example']);
    const carried = secret.carried();
    expect(carried).toBeInstanceOf(Carried);
    expect([carried?.name, listed(carried?.bound)]).toEqual(['API_KEY', ['api.example']]);
    expect(JSON.stringify(carried)).toBe(
        '{"name":"API_KEY","bound":{"hosts":["api.example"],"plain":false}}',
    );
    expect(said(carried?.misdirected('evil.example', true))).toEqual(
        said(secret.misdirected('evil.example', true)),
    );
    expect(said(carried?.misdirected('api.example', false))).toEqual([
        'plain',
        'API_KEY',
        'api.example',
    ]);
    expect(carried?.misdirected('api.example', true)).toBeUndefined();
    expect(Secret.of(VALUE).onlyTo(['api.example']).carried()?.name).toBeUndefined();
});

test('a text names its bound secrets in their order, and is bound to what all of them take', () => {
    const one = Secret.named('ONE', VALUE).onlyTo(['a.example', 'b.example', 'c.example']);
    const two = Secret.named('TWO', VALUE).boundTo(Bound.of(['b.example', 'c.example']));
    const three = Secret.named('THREE', VALUE).onlyTo(['c.example', 'd.example']);
    const free = Secret.named('FREE', VALUE);
    const text = SecretText.of('a=').andSecret(one).andSecret(free).and('&b=').andSecret(two);
    expect(text.carried().map((carried) => carried.name)).toEqual(['ONE', 'TWO']);
    expect(listed(text.bound())).toEqual(['b.example', 'c.example']);
    expect(listed(text.andSecret(three).bound())).toEqual(['c.example']);
    expect(listed(SecretText.of(three).bound())).toEqual(['c.example', 'd.example']);
    expect(SecretText.of('plain').andSecret(free).carried()).toEqual([]);
    expect(SecretText.of('plain').andSecret(free).bound()).toBeUndefined();
    expect(SecretText.empty().bound()).toBeUndefined();
    const plain = (hosts: string[]) => Secret.of(VALUE).boundTo(Bound.of(hosts).overPlain());
    expect(
        SecretText.of(plain(['a.example']))
            .andSecret(plain(['a.example']))
            .bound()
            ?.takesPlain(),
    ).toBe(true);
    expect(
        SecretText.of(plain(['a.example']))
            .andSecret(one)
            .bound()
            ?.takesPlain(),
    ).toBe(false);
});

test('a whole text is one secret, held as the text is and issued for no time', () => {
    const hook = Secret.named('HOOK', VALUE)
        .withExpires(new Date('2026-01-01T00:00:00Z'))
        .onlyTo(['api.example']);
    const url = SecretText.of('https://api.example/').andSecret(hook).andSecret(Secret.of('x'));
    const whole = url.whole();
    expect(whole.expose()).toBe(url.expose());
    expect([whole.name, listed(whole.bound), whole.expires]).toEqual([
        'HOOK',
        ['api.example'],
        undefined,
    ]);
    const made = url.derived('again');
    expect([made.expose(), made.name, listed(made.bound)]).toEqual([
        'again',
        'HOOK',
        ['api.example'],
    ]);
});

test('no showing of a bound secret, of its binding or of a refusal holds the value', () => {
    const secret = Secret.named('API_KEY', VALUE).onlyTo(['api.example']);
    const refused = secret.misdirected('evil.example', true);
    const text = SecretText.of('key=').andSecret(secret);
    const holders: unknown[] = [
        secret,
        secret.bound,
        secret.carried(),
        refused,
        text,
        text.carried(),
        secret.derived(VALUE),
        { secret, refused },
    ];
    for (const holder of holders) {
        const shown = [
            JSON.stringify(holder),
            String(holder),
            inspect(holder),
            inspect(holder, { showHidden: true, depth: Infinity }),
            inspect(holder, { customInspect: false, depth: Infinity }),
            inspect(holder, {
                showHidden: true,
                customInspect: false,
                depth: Infinity,
                getters: true,
            }),
            format('%s %o %O %j', holder, holder, holder, holder),
            JSON.stringify(structuredClone(holder)),
            JSON.stringify(Object.entries(holder as object)),
            JSON.stringify(Object.getOwnPropertyNames(holder)),
            JSON.stringify({ ...(holder as object) }),
        ];
        for (const one of shown) {
            expect(one).not.toContain(VALUE);
        }
    }
    expect(Object.keys(secret)).toEqual(['name']);
    expect(Object.keys(refused as object)).toEqual(['kind', 'secretName', 'host']);
    expect(String(refused)).toContain('API_KEY');
    expect(String(refused)).toContain('evil.example');
});

test('a vector of bound hosts is answered by its shape, as workerd asks it', () => {
    expect(answer({ hosts: ['B.example', 'a.example'] })).toEqual(['a.example', 'b.example']);
    expect(
        answer({
            bound: [{ hosts: ['api.example'], plain: false }],
            name: null,
            value: VALUE,
            host: 'evil.example',
            secure: true,
        }),
    ).toEqual({
        refused: { kind: 'unlisted', secret: null, host: 'evil.example' },
        printed: false,
    });
    expect(
        answer({
            bound: [{ hosts: ['api.example'], plain: true }],
            name: 'API_KEY',
            value: VALUE,
            host: null,
            secure: false,
        }),
    ).toEqual({ refused: { kind: 'hostless', secret: 'API_KEY', host: null }, printed: false });
    expect(answer({ bound: [], name: 'API_KEY', value: VALUE, host: null, secure: false })).toEqual(
        { refused: null, printed: false },
    );
    expect(() => answer({ hosts: [], more: 1 })).toThrow('does not know how to answer more');
    expect(() => answer({ bound: [], more: 1 })).toThrow('does not know how to answer more');
});

test('a refusal says the message it is made of', () => {
    const secret = Secret.named('API_KEY', VALUE).onlyTo(['api.example']);
    expect(JSON.stringify(secret.misdirected('evil.example', true)?.said)).toBe(
        '{"id":"secret.misdirected.named","arguments":{"refusal":' +
            '{"id":"secret.misdirected.unlisted","arguments":{"host":"evil.example"}},' +
            '"name":"API_KEY"}}',
    );
    const refused = thrown(() => Bound.of(['api.example', '']));
    expect(refused instanceof BoundError && JSON.stringify(refused.said)).toBe(
        '{"id":"secret.bound.not_a_host","arguments":{"place":2,"fault":' +
            '{"id":"idna.host.empty","arguments":{}},"at":0}}',
    );
});
