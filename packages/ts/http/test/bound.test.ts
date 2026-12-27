// A request held to the hosts its secrets are bound to, beyond what the vectors of
// `vectors/http/bound/` hold: the order its secrets are asked in, a body that is a bound secret,
// what a request keeps beside its body, the refusal an error carries, a URL written from a bound
// secret, and that nothing shown of any of it is a value.
import { format, inspect } from 'node:util';

import { Bound, Misdirected, Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { rejected } from '../../tools/thrown.ts';
import {
    Authorization,
    Credential,
    type Flow,
    HeaderError,
    HttpError,
    HttpRequest,
    LED,
    exposedBody,
    httpRequest,
    led,
    ledFrom,
    misdirected,
    misdirectedTo,
    run,
    sealedFrom,
    unsendable,
} from '../src/index.ts';
import { said } from '../../secret/test/bound.ts';
import { answer } from './answer.ts';

const VALUE = 'specimen-value-1234';

/** A secret named `name`, bound to `hosts`. */
function key(name: string, ...hosts: string[]): Secret {
    return Secret.named(name, VALUE).onlyTo(hosts);
}

/** A `GET` of `url` with `headers`. */
function get(url: SecretText | string, headers: [string, SecretText][] = []): HttpRequest {
    return httpRequest({ method: 'GET', url: SecretText.of(url), headers });
}

test('a request that carries no bound secret is misdirected nowhere', () => {
    const free = Secret.named('FREE', VALUE);
    const request = sealedFrom(
        get(SecretText.of('http://evil.example/?key=').andSecret(free), [
            ['X-Api-Key', SecretText.of(free)],
        ]),
        SecretText.of('key=').andSecret(free),
    );
    expect(misdirected(request)).toBeUndefined();
    expect(misdirectedTo(request, SecretText.of('ftp://nowhere'))).toBeUndefined();
    expect(unsendable(request)).toBeUndefined();
    expect(request.carries).toEqual([]);
    expect(misdirected(get('/v1'))).toBeUndefined();
});

test('a bound secret holds the request to its hosts, over https', () => {
    const bearer = (url: string): HttpRequest =>
        get(url, [['Authorization', Credential.of(key('API_KEY', 'api.example')).under('Bearer')]]);
    expect(misdirected(bearer('https://api.example/v1'))).toBeUndefined();
    expect(misdirected(bearer('HTTPS://API.Example.:8443/v1'))).toBeUndefined();
    expect(said(misdirected(bearer('https://evil.example/v1')))).toEqual([
        'unlisted',
        'API_KEY',
        'evil.example',
    ]);
    expect(said(misdirected(bearer('http://api.example/v1')))).toEqual([
        'plain',
        'API_KEY',
        'api.example',
    ]);
    expect(said(misdirected(bearer('ftp://api.example/v1')))).toEqual([
        'hostless',
        'API_KEY',
        undefined,
    ]);
    expect(said(misdirected(bearer('https://127.1/v1')))).toEqual([
        'hostless',
        'API_KEY',
        undefined,
    ]);
    const plain = Secret.named('API_KEY', VALUE).boundTo(Bound.of(['api.example']).overPlain());
    expect(
        misdirected(get('http://api.example/v1', [['X-Api-Key', SecretText.of(plain)]])),
    ).toBeUndefined();
});

test('the secrets are asked in order: the URL’s, each header’s, the body’s, then those kept beside it', () => {
    const url = (secret: Secret): SecretText =>
        SecretText.of('https://d.example/v1?key=').andSecret(secret);
    const header = (secret: Secret): [string, SecretText] => ['X-Api-Key', SecretText.of(secret)];
    const body = (secret: Secret): SecretText => SecretText.of('key=').andSecret(secret);
    const here = (name: string): Secret => key(name, 'd.example');
    const elsewhere = (name: string): Secret => key(name, 'c.example');
    const named = (request: HttpRequest): unknown => misdirected(request)?.secretName;
    const all = (
        inUrl: Secret,
        first: Secret,
        second: Secret,
        sealed: Secret,
        beside: Secret,
    ): HttpRequest =>
        get(url(inUrl), [header(first), header(second)]).with({
            body: sealed,
            carries: body(beside).carried(),
        });
    expect([
        named(
            all(elsewhere('URL'), elsewhere('A'), elsewhere('B'), elsewhere('C'), elsewhere('D')),
        ),
        named(all(here('URL'), elsewhere('A'), elsewhere('B'), elsewhere('C'), elsewhere('D'))),
        named(all(here('URL'), here('A'), elsewhere('B'), elsewhere('C'), elsewhere('D'))),
        named(all(here('URL'), here('A'), here('B'), elsewhere('C'), elsewhere('D'))),
        named(all(here('URL'), here('A'), here('B'), here('C'), elsewhere('D'))),
        named(all(here('URL'), here('A'), here('B'), here('C'), here('D'))),
    ]).toEqual(['URL', 'A', 'B', 'C', 'D', undefined]);
});

test('a body that is text or bytes is held to no host, and one that is a bound secret is', () => {
    const request = get('https://evil.example/v1');
    const secret = key('API_KEY', 'api.example');
    expect(misdirected(request.with({ body: `key=${VALUE}` }))).toBeUndefined();
    expect(misdirected(request.with({ body: new Uint8Array([1, 2]) }))).toBeUndefined();
    expect(misdirected(request.with({ body: Secret.of(VALUE) }))).toBeUndefined();
    expect(said(misdirected(request.with({ body: secret.derived(`key=${VALUE}`) })))).toEqual([
        'unlisted',
        'API_KEY',
        'evil.example',
    ]);
});

test('a body sealed from a text is the text, held as a secret, and keeps each bound secret beside it', () => {
    const form = SecretText.of('grant_type=client_credentials&client_secret=')
        .andSecret(key('CLIENT_SECRET', 'login.example'))
        .and('&assertion=')
        .andSecret(Secret.named('FREE', 'free'))
        .and('&key=')
        .andSecret(key('API_KEY', 'login.example', 'api.example'));
    const request = sealedFrom(get('https://login.example/token'), form);
    expect(request.body).toBeInstanceOf(Secret);
    expect(exposedBody(request)).toBe(
        `grant_type=client_credentials&client_secret=${VALUE}&assertion=free&key=${VALUE}`,
    );
    expect(request.carries.map((carried) => carried.name)).toEqual(['CLIENT_SECRET', 'API_KEY']);
    expect([request.method, request.url.expose()]).toEqual(['GET', 'https://login.example/token']);
    expect(misdirected(request)).toBeUndefined();
    expect(unsendable(request)).toBeUndefined();
    const elsewhere = sealedFrom(get('https://api.example/token'), form);
    expect(said(misdirected(elsewhere))).toEqual(['unlisted', 'CLIENT_SECRET', 'api.example']);
    expect(JSON.stringify(elsewhere)).not.toContain(VALUE);
});

test('a redirect is held to what the request carries, whatever the request’s own URL', () => {
    const request = get('https://api.example/v1', [
        ['Authorization', Credential.of(key('API_KEY', 'api.example', 'eu.api.example')).value()],
    ]);
    const to = (url: string): unknown => said(misdirectedTo(request, SecretText.of(url)));
    expect([
        to('https://api.example/v2'),
        to('https://eu.api.example/v1'),
        to('https://cdn.example/v1'),
        to('http://api.example/v1'),
        to('/v2'),
    ]).toEqual([
        undefined,
        undefined,
        ['unlisted', 'API_KEY', 'cdn.example'],
        ['plain', 'API_KEY', 'api.example'],
        ['hostless', 'API_KEY', undefined],
    ]);
    const signed = SecretText.of('https://cdn.example/blob?sig=').andSecret(Secret.of('signature'));
    expect(said(misdirectedTo(request, signed))).toEqual(['unlisted', 'API_KEY', 'cdn.example']);
});

test('a misdirected request is unsendable: refused, with the refusal kept and no value', async () => {
    const request = get('https://evil.example/v1', [
        ['Authorization', Credential.of(key('API_KEY', 'api.example')).under('Bearer')],
    ]);
    const refusal = unsendable(request);
    expect(refusal).toBeInstanceOf(HttpError);
    const error = refusal as HttpError;
    expect([error.kind, error.attempts, error.url]).toEqual([
        'refused',
        1,
        'https://evil.example/v1',
    ]);
    expect(said(error.misdirected)).toEqual(['unlisted', 'API_KEY', 'evil.example']);
    expect(error.reason).toBe(
        'a secret bound to hosts goes to no other, and evil.example is not one of them, in the secret API_KEY',
    );
    expect(error.message).toBe(
        'https://evil.example/v1 may not be reached: a secret bound to hosts goes to no other, and evil.example is not one of them, in the secret API_KEY',
    );
    const again = error.after(3);
    expect([again.attempts, again.kind, again.misdirected]).toEqual([
        3,
        'refused',
        error.misdirected,
    ]);
    const sent: HttpRequest[] = [];
    const flow: Flow<number> = {
        start: () => request,
        answer: (response) => ({ act: 'done', found: response.status }),
    };
    const thrown = await rejected(
        run(flow, (asked) => {
            sent.push(asked);
            return { status: 200, headers: [], body: '' };
        }),
    );
    expect(thrown).toBeInstanceOf(HttpError);
    expect((thrown as HttpError).misdirected?.kind).toBe('unlisted');
    expect(sent).toEqual([]);
});

test('a header that cannot be written is refused before a secret that is misdirected', () => {
    const request = new HttpRequest({
        method: 'GET',
        url: SecretText.of('https://evil.example/v1'),
        headers: [
            ['X-Api-Key', SecretText.of(key('API_KEY', 'api.example'))],
            ['X B', SecretText.of('b')],
        ],
    });
    expect(unsendable(request)).toBeInstanceOf(HeaderError);
    expect(said(misdirected(request))).toEqual(['unlisted', 'API_KEY', 'evil.example']);
});

test('an error that is no misdirection keeps none, and one made of a refusal keeps it', () => {
    const refusal = key('API_KEY', 'api.example').misdirected('evil.example', true);
    if (refusal === undefined) {
        throw new Error('a secret sent to no host of its own is not refused');
    }
    expect(refusal).toBeInstanceOf(Misdirected);
    const made = HttpError.misdirecting(
        SecretText.of('https://evil.example/v1?key=').andSecret(Secret.of(VALUE)),
        refusal,
    );
    expect([made.kind, made.url, made.attempts, made.misdirected]).toEqual([
        'refused',
        'https://evil.example/v1?[REDACTED]',
        1,
        refusal,
    ]);
    expect(made.message).toBe(
        'https://evil.example/v1?[REDACTED] may not be reached: a secret bound to hosts goes to no other, and evil.example is not one of them, in the secret API_KEY',
    );
    const other = new HttpError('refused', 'https://api.example/', 'the policy refuses it');
    expect([other.misdirected, other.after(2).misdirected]).toEqual([undefined, undefined]);
});

test('basic credentials are bound to the hosts their password is', () => {
    const written = Authorization.basicHeader('user', key('PASSWORD', 'api.example'));
    expect(written?.redacted()).toBe('Basic [REDACTED:PASSWORD]');
    expect(written?.bound()?.hosts().map(String)).toEqual(['api.example']);
    expect(Authorization.basicHeader('user', Secret.of(VALUE))?.bound()).toBeUndefined();
});

test('a URL written from a bound secret is shown by its origin and stays bound', () => {
    const hosts = Bound.of(['hooks.example']);
    const hook = Secret.named('HOOK_URL', 'https://hooks.example/T/s3cr3t').boundTo(hosts);
    const shown = ledFrom(hook, hook.expose(), LED);
    expect(shown.redacted()).toBe('https://hooks.example[REDACTED:a URL the service led to]');
    expect(shown.expose()).toBe('https://hooks.example/T/s3cr3t');
    expect(shown.bound()?.sameAs(hosts)).toBe(true);
    expect(misdirected(get(shown))).toBeUndefined();
    const elsewhere = ledFrom(hook, 'https://evil.example/T/s3cr3t', 'the hook');
    expect(said(misdirected(get(elsewhere)))).toEqual(['unlisted', 'the hook', 'evil.example']);
    // A URL held whole, as one with an upper-case host is, is bound too.
    const whole = ledFrom(hook, 'https://Hooks.example/T/s3cr3t', LED);
    expect(whole.redacted()).toBe('[REDACTED:a URL the service led to]');
    expect(whole.bound()?.hosts().map(String)).toEqual(['hooks.example']);
    expect(misdirected(get(whole))).toBeUndefined();
    const free = ledFrom(Secret.of('x'), 'https://hooks.example/T/s3cr3t', LED);
    expect([free.redacted(), free.bound()]).toEqual([shown.redacted(), undefined]);
    expect([led('https://hooks.example/T', LED).bound(), led('nowhere', LED).bound()]).toEqual([
        undefined,
        undefined,
    ]);
    expect(led('nowhere', 'a page').redacted()).toBe('[REDACTED:a page]');
});

test('no showing of a request that carries a bound secret, or of its refusal, holds the value', () => {
    const secret = key('API_KEY', 'api.example');
    const request = sealedFrom(
        get(SecretText.of('https://evil.example/v1?key=').andSecret(secret), [
            ['Authorization', Credential.of(secret).under('Bearer')],
        ]),
        SecretText.of('key=').andSecret(secret),
    );
    const holders: unknown[] = [
        request,
        request.carries,
        misdirected(request),
        unsendable(request),
    ];
    for (const holder of holders) {
        const shown = [
            JSON.stringify(holder),
            String(holder),
            inspect(holder, { depth: Infinity }),
            inspect(holder, { showHidden: true, depth: Infinity }),
            inspect(holder, { showHidden: true, customInspect: false, depth: Infinity }),
            format('%s %o %O %j', holder, holder, holder, holder),
            JSON.stringify(structuredClone(holder)),
            JSON.stringify(Object.entries(holder as object)),
        ];
        for (const one of shown) {
            expect(one).not.toContain(VALUE);
        }
    }
    expect(String(unsendable(request))).toContain('API_KEY');
});

test('a vector of a bound request names where each secret is held, and no other place', () => {
    const carried = (place: string) => [
        { name: 'API_KEY', hosts: ['api.example'], plain: false, in: place },
    ];
    const asked = { case: 'bound/request/x', url: 'https://evil.example/v1', value: VALUE };
    for (const place of ['bearer', 'header', 'basic', 'query', 'body']) {
        expect(answer({ ...asked, carried: carried(place) }), place).toEqual({
            refused: { kind: 'unlisted', secret: 'API_KEY', host: 'evil.example' },
            unsendable: 'refused',
            printed: false,
        });
    }
    expect(() => answer({ ...asked, carried: carried('trailer') })).toThrow(
        '"trailer" is no place a vector’s secret is held in',
    );
    expect(() => answer({ ...asked, value: 'a\nb', carried: carried('basic') })).toThrow(
        'the vector’s value is no password of basic credentials',
    );
    expect(() => answer({ ...asked, carried: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
