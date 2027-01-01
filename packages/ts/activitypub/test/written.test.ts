// What a signature's input writes and reads at the edge of each rule, the target it is made for, and
// what a delivery is signed with where its body, its key or its clock is at one.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { type HttpRequest, httpRequest } from '@nightworksio/lunarlight-http';
import { EARLIEST_TIMESTAMP } from '@nightworksio/lunarlight-shared';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import type { Bare } from '@nightworksio/lunarlight-http';
import { expect, test } from 'vitest';

import { Input, Presented } from '../src/message.ts';
import { outbox, signingJwk } from '../src/index.ts';

/** The kind `run` is refused with, or nothing where it is not. */
function kindOf(run: () => unknown): unknown {
    try {
        run();
        return undefined;
    } catch (error) {
        return (error as { kind?: unknown }).kind;
    }
}

const presented = (input: string): Presented =>
    Presented.find(
        [
            ['Signature-Input', `sig=${input}`],
            ['Signature', 'sig=:AQ==:'],
        ],
        'sig',
        8192,
    );

/** How a parameter of `bare` is written. */
const params = (bare: Bare): string => new Input([], new Map([['p', bare]])).params();

test('a time is one a moment holds, the earliest among them', () => {
    expect(kindOf(() => presented(`();created=${EARLIEST_TIMESTAMP}`))).toBeUndefined();
    expect(kindOf(() => presented(`();created=${EARLIEST_TIMESTAMP - 1}`))).toBe('parameter');
});

test('a component is no name a field cannot have, and takes no parameter it does not read', () => {
    for (const input of ['("a b")', '("dict";name="a")', '("accept:")']) {
        expect(
            kindOf(() => presented(input)),
            input,
        ).toBe('component');
    }
});

test('a parameter is written as its kind is, and one that cannot be is refused', () => {
    expect(params({ kind: 'decimal', thousandths: 0 })).toBe('();p=0.0');
    expect(params({ kind: 'decimal', thousandths: -500 })).toBe('();p=-0.5');
    expect(params({ kind: 'token', value: 'a/b:c' })).toBe('();p=a/b:c');
    expect(kindOf(() => params({ kind: 'token', value: 'a b' }))).toBe('unwritable');
    expect(params({ kind: 'display', value: 'a ~\u007f\u001f' })).toBe('();p=%"a ~%7f%1f"');
});

test('a label is a key whole', () => {
    const input = new Input([], new Map());
    expect(input.fields('sig', new Uint8Array(1))).toEqual(['sig=()', 'sig=:AA==:']);
    expect(kindOf(() => input.fields('sig a', new Uint8Array(1)))).toBe('unwritable');
});

test('a target is refused that a URL parser would read only once it has dropped a part of it', () => {
    const at = (uri: string) => {
        const target = { method: 'GET', target: uri, headers: [] };
        return kindOf(() => presented('("@authority")').base(target));
    };
    expect(at('https://inbox.example/')).toBeUndefined();
    for (const uri of [
        ' https://inbox.example/',
        'ht\ttps://inbox.example/',
        'https://inbox.example\\evil/',
        'foo:///path',
    ]) {
        expect(at(uri), uri).toBe('target');
    }
});

test('each line of a field asked for as bytes is a byte sequence of its own', () => {
    const headers = [
        ['X-Bytes', 'a'],
        ['x-bytes', 'b'],
    ] as const;
    const base = presented('("x-bytes";bs)').base({ method: 'GET', target: 'https://a/', headers });
    expect(base.split('\n')[0]).toBe('"x-bytes";bs: :YQ==:, :Yg==:');
});

const KEY = 'https://social.example/users/ana#main-key';
const clock = new StoppedClock(new Date('2027-01-15T08:00:00Z'));
const jwk = {
    kty: 'OKP',
    crv: 'Ed25519',
    d: 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A',
    x: '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo',
};
const signing = () => signingJwk(Secret.of(JSON.stringify(jwk)));
const asked = (url: string, body?: string): HttpRequest =>
    httpRequest({
        method: 'POST',
        url: SecretText.of(url),
        ...(body === undefined ? {} : { body }),
    });

test('a delivery with a body of nothing is signed with no digest', async () => {
    const names = async (body?: string): Promise<string[]> => {
        const request = asked('https://inbox.example/inbox', body);
        const sent = await outbox.signMessage(request, KEY, await signing(), clock);
        return sent.headers.map(([name]) => name);
    };
    expect(await names('a')).toContain('Content-Digest');
    expect(await names('')).not.toContain('Content-Digest');
    expect(await names()).not.toContain('Content-Digest');
});

test('a message of no host, or for a key none is signed with, is refused before its id is', async () => {
    const key = await signing();
    const unsigned = { ...key, kind: 'ml_dsa_65' } as const;
    const there = asked('https://inbox.example/inbox');
    for (const [request, by, kind] of [
        [asked('foo:/inbox'), key, 'bad_id'],
        [asked('not a url'), key, 'bad_id'],
        [there, unsigned, 'algorithm'],
        [there, key, 'unwritable'],
    ] as const) {
        await expect(outbox.signMessage(request, 'k\u00e9y', by, clock)).rejects.toMatchObject({
            kind,
        });
    }
});

test('a moment no date names is refused by the field it is for', async () => {
    const late = { now: () => new Date(8.64e15) };
    const request = asked('https://inbox.example/inbox');
    await expect(outbox.sign(request, KEY, await signing(), late)).rejects.toMatchObject({
        kind: 'malformed',
        message: expect.stringContaining('date') as string,
    });
});
