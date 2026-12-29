import { expect, test } from 'vitest';

import { kindOf, thrown } from '../../tools/thrown.ts';
import { BOUNDS, Presented, type Target, header, signingString } from '../src/cavage.ts';

// Held to how the signature's reader reads a `Signature` header; the shared vectors hold the rest.

const found = (value: string): Presented => Presented.find([['Signature', value]], BOUNDS);
const target = (url: string, headers: Target['headers'] = []): Target => ({
    method: 'GET',
    target: url,
    headers,
});

test('a header is read with space around its parameters, and nothing else between them', () => {
    const read = found('  keyId=  "k"  ,  signature="AQ=="  ,headers= date');
    expect([read.keyId, read.covered, [...read.signature]]).toEqual(['k', ['date'], [1]]);
    for (const wrong of [
        'keyId="k"xsignature="AQ=="',
        'keyId="k"signature="AQ=="',
        'keyId="k",key id="x",signature="AQ=="',
        'keyId="k",key-id="x",signature="AQ=="',
        'keyId="k",algorithm=,signature="AQ=="',
        'keyId="k",signature="AQ==',
        'keyId="",signature="AQ=="',
        'keyId="k"',
        'keyId="k",signature=""',
        '  ',
    ]) {
        expect(
            kindOf(() => found(wrong)),
            wrong,
        ).toBe('malformed');
    }
    expect(kindOf(() => found('keyId="k",signature="AQ==",headers=""'))).toBe('nothing');
});

test('a refusal says which header is missing or malformed', () => {
    const signed = 'keyId="k",signature="AQ=="';
    const said = (call: () => unknown): string => (thrown(call) as Error).message;
    const malformed = said(() => found('keyId'));
    expect(malformed).toContain('the signature header');
    for (const wrong of [
        () => found('keyId="k"'),
        () => found(`${signed},created=x`),
        () => found(`${signed},created=99999999999999`),
        () => found(`${signed},headers="a/b"`),
        () =>
            Presented.find(
                [
                    ['Signature', signed],
                    ['Signature', signed],
                ],
                BOUNDS,
            ),
    ]) {
        expect(said(wrong)).toBe(malformed);
    }
    const dated = (headers: Target['headers']): string =>
        said(() => {
            found(signed).meets([], 0, 0, target('https://a.example/', headers), 0);
        });
    expect(dated([])).toContain('no date,');
    expect(dated([['Date', 'x']])).toBe(malformed.replace('signature header', 'date header'));
});

test('a signature covers as many names as are read, and a time with a fraction', () => {
    const names = Array.from({ length: BOUNDS.covered }, (_, at) => `x-${String(at)}`);
    const most = found(`keyId="k",signature="AQ==",headers="${names.join(' ')}"`);
    expect(most.covered).toHaveLength(BOUNDS.covered);
    const more = `keyId="k",signature="AQ==",headers="${names.join(' ')} x"`;
    expect(kindOf(() => found(more))).toBe('too_many');
    const timed = found('keyId="k",signature="AQ==",created=1.25,headers="(created)"');
    expect(timed.signingString(target('https://a.example/'))).toBe('(created): 1.25');
});

test('a signature made later than now or expired is refused within the skew alone', () => {
    // It covers no time it was made at, so one within the skew is refused as undated.
    const signature = found(
        'keyId="k",signature="AQ==",created=1000,expires=2000,headers="(request-target)"',
    );
    const at = (now: number): unknown =>
        kindOf(() => {
            signature.meets([], 5000, 0, target('https://a.example/'), now);
        });
    expect([at(995_000), at(994_999)]).toEqual(['undated', 'early']);
    expect([at(2_005_000), at(2_005_001)]).toEqual(['undated', 'expired']);
});

test('only hs2019 names an algorithm that covers its own times', () => {
    const request = target('https://a.example/');
    const created = { written: '1', at: 1000 };
    expect(signingString(['(created)'], 'hs2019', request, created)).toBe('(created): 1');
    for (const named of ['rsa-sha256', 'hmac-sha256', 'ecdsa-sha256'] as const) {
        expect(kindOf(() => signingString(['(created)'], named, request, created))).toBe('legacy');
    }
    expect(kindOf(() => signingString(['(foo)'], 'hs2019', request))).toBe('component');
});

test('the request target is the path of an absolute URI with a host and no user', () => {
    const line = (url: string): string =>
        signingString(['(request-target)'], undefined, target(url));
    expect(line('https://a.example/p?q')).toBe('(request-target): get /p?q');
    expect(line('https://a.example')).toBe('(request-target): get /');
    expect(line('https://a.example:8443/p')).toBe('(request-target): get /p');
    expect(line('https://[::1]/p')).toBe('(request-target): get /p');
    expect(line('https://[::1]:8443/p')).toBe('(request-target): get /p');
    expect(line('a+b.c-d://h/p')).toBe('(request-target): get /p');
    expect(line('https://0x7f.1:65535/p')).toBe('(request-target): get /p');
    expect(line('https://B%C3%BCcher.example/p')).toBe('(request-target): get /p');
    expect(line('file://localhost/p')).toBe('(request-target): get /p');
    for (const wrong of [
        'https://a.example:x/p',
        'https://a.example:1x/p',
        'https://a@a.example/p',
        'https://:443/p',
        'https:///p',
        '//a.example/p',
        '/p',
        '1https://a.example/p',
        'h_s://a.example/p',
        ' https://a.example/p',
        'ht\ttps://a.example/p',
        'https://a.example:8\t443/p',
        'foo://h:65536/p',
        'foo://h:1x/p',
        'https://not a host/p',
        'https://a.exa<mple/p',
        'https://a%00.example/p',
        'https://a\\b.example/p',
        'https://a\tb.example/p',
        'https://[::1/p',
        'https://256.0.0.1/p',
        'https://a.example:65536/p',
        'foo://not a host/p',
        'foo:///p',
        'foo://:80/p',
    ]) {
        expect(
            kindOf(() => line(wrong)),
            wrong,
        ).toBe('target');
    }
});

test('the values of a header are joined, and a line folded with space made one', () => {
    const line = (...values: string[]): string =>
        signingString(
            ['x-a'],
            undefined,
            target(
                'https://a.example/',
                values.map((value): [string, string] => ['X-A', value]),
            ),
        );
    expect(line('1', '2')).toBe('x-a: 1, 2');
    expect(line('a \r\n \t b\n c')).toBe('x-a: a b c');
    for (const broken of ['a\r b', 'a\nb c', 'a\n \nb']) {
        expect(
            kindOf(() => line(broken)),
            JSON.stringify(broken),
        ).toBe('broken');
    }
});

test('a key id is printable ASCII and no quote', () => {
    expect(header('k', 'hs2019', ['date'])).toBe('keyId="k",algorithm="hs2019",headers="date"');
    for (const wrong of ['', 'a"b', 'é']) {
        expect(
            kindOf(() => header(wrong, 'hs2019', ['date'])),
            wrong,
        ).toBe('key_id');
    }
});

test('only a signature that meets its demands is verified, and one that does not hold is forged', async () => {
    const signature = found('keyId="k",signature="AQI=",created=1000,headers="(created)"');
    const met = signature.meets([], 0, Infinity, target('https://a.example/'), 1_000_000);
    expect(met.presented).toBe(signature);
    const seen: [string, number[]][] = [];
    const verifies =
        (holds: boolean) =>
        (message: Uint8Array, bytes: Uint8Array): Promise<boolean> => {
            seen.push([new TextDecoder().decode(message), [...bytes]]);
            return Promise.resolve(holds);
        };
    await expect(met.verify(verifies(true), target('https://a.example/'))).resolves.toBeUndefined();
    expect(seen).toEqual([['(created): 1000', [1, 2]]]);
    await expect(met.verify(verifies(false), target('https://a.example/'))).rejects.toMatchObject({
        kind: 'forged',
    });
});
