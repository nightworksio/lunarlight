import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { type JwkSet, Limits } from '@nightworksio/lunarlight-crypto';
import {
    type HttpRequest,
    type HttpResponse,
    headerIn,
    misdirectedTo,
} from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { rejected, thrown } from '../../tools/thrown.ts';
import { Failure, type Keeping, MOST_ANSWER_BYTES, Metadata, ProviderKeys } from '../src/index.ts';
import { freshness } from '../src/freshness.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

const ISSUER = 'https://id.example';
const KEYS = 'https://id.example/keys';

/** The public key of RFC 8037, appendix A.2, as a member of a set. */
const ed25519 = (kid: string, more: object = {}) => ({
    kty: 'OKP',
    crv: 'Ed25519',
    kid,
    x: '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo',
    ...more,
});

/** The public key of RFC 7515, appendix A.3, as a member of a set. */
const p256 = (kid: string) => ({
    kty: 'EC',
    crv: 'P-256',
    kid,
    x: 'f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU',
    y: 'x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0',
});

const setOf = (...keys: readonly object[]) => JSON.stringify({ keys });

/** An answer that may be kept for `seconds`, of the set `body`. */
const lasting = (seconds: number, body: string): HttpResponse => ({
    status: 200,
    headers: [['Cache-Control', `max-age=${seconds}`]],
    body,
});

/** An answer that may be kept for ten minutes, of the key `kid` alone. */
const holding = (kid: string) => lasting(600, setOf(ed25519(kid)));

const metadata = (uri: string | undefined) =>
    Metadata.readAllowingHttp(
        { status: 200, headers: [], body: JSON.stringify({ issuer: ISSUER, jwks_uri: uri }) },
        ISSUER,
    );

/** What a provider answers, or nothing where it does not. */
type Answer = HttpResponse | undefined;

/** A provider's keys, a clock that starts at 1970, and a provider that gives each answer once. */
class World {
    readonly keys: ProviderKeys;
    readonly clock = new StoppedClock(new Date(0));
    readonly sent: HttpRequest[] = [];
    readonly #answers: Answer[];

    constructor(answers: readonly Answer[], keeping?: Keeping, uri = KEYS) {
        this.keys = new ProviderKeys(metadata(uri), keeping);
        this.#answers = [...answers];
    }

    readonly send = (request: HttpRequest): HttpResponse => {
        this.sent.push(request);
        const answer = this.#answers.shift();
        if (answer === undefined) {
            throw new Error('nothing answered');
        }
        return answer;
    };

    after(seconds: number): void {
        this.clock.advance(seconds * 1000);
    }

    /** The ids of the keys found for `kid`, or why none was. */
    async asked(
        kid: string | undefined,
        algorithm: 'Ed25519' | 'EcdsaP256Sha256' | 'HmacSha256' = 'Ed25519',
    ): Promise<unknown> {
        return await settled(this.keys.key(this.send, this.clock, kid, algorithm));
    }
}

/** The ids of the keys `found` holds, or the kind it is refused as. */
async function settled(found: Promise<JwkSet>): Promise<unknown> {
    try {
        return (await found).keys().map((key) => key.id());
    } catch (error) {
        return (error as Failure).kind;
    }
}

describe('how long an answer is kept', () => {
    const fresh = (field: string, age?: string) =>
        freshness([
            ['cache-control', field],
            ...(age === undefined ? [] : [['Age', age] as const]),
        ]);

    test('is what its max-age says, in any case and quoted', () => {
        for (const field of [
            'max-age=600',
            'public, max-age=600, must-revalidate',
            'Public,\tMAX-AGE = 600 ,x=y',
            'max-age="600"',
            'max-age=0600',
        ]) {
            expect([field, fresh(field)]).toEqual([field, 600]);
        }
        expect(fresh('max-age=99999999999999999999999')).toBe(Number.MAX_SAFE_INTEGER);
    });

    test('is nothing where it says nothing to use', () => {
        for (const field of [
            '',
            'public',
            's-maxage=600',
            'max-age',
            'max-age=',
            'max-age="600',
            'max-age=600"',
            'max-age=-600',
            'max-age=6e2',
            'no-store, max-age=600',
            'max-age=600, No-Cache',
            'max-age=600, max-age=ten',
        ]) {
            expect([field, fresh(field)]).toEqual([field, 0]);
        }
        expect(freshness([])).toBe(0);
        expect(freshness([['Age', '100']])).toBe(0);
    });

    test('is the least of two that differ, and less the time spent in a cache', () => {
        expect(fresh('max-age=60, max-age=600')).toBe(60);
        expect(
            freshness([
                ['Cache-Control', 'max-age=600'],
                ['cache-control', 'max-age=60'],
            ]),
        ).toBe(60);
        expect(fresh('max-age=600', '100')).toBe(500);
        expect(fresh('max-age=600', ' 100')).toBe(500);
        expect(fresh('max-age=600', '601')).toBe(0);
        expect(fresh('max-age=600', 'old')).toBe(600);
    });
});

describe("a provider's keys", () => {
    test('are kept as long as their answer says', async () => {
        const world = new World([holding('one'), holding('one')]);
        expect(await world.asked('one')).toEqual(['one']);
        world.after(599);
        expect(await world.asked('one')).toEqual(['one']);
        expect(world.sent).toHaveLength(1);
        world.after(1);
        expect(await world.asked('one')).toEqual(['one']);
        expect(world.sent).toHaveLength(2);
    });

    test('are kept within a least and a most', async () => {
        const cases: [Keeping, number, number][] = [
            [{}, 0, 300],
            [{ least: 40 }, 0, 40],
            [{}, 90_000, 86_400],
            [{ most: 400 }, 90_000, 400],
            [{ most: 60 }, 0, 60],
        ];
        for (const [keeping, said, lasts] of cases) {
            const answer = lasting(said, setOf(ed25519('one')));
            const world = new World([answer, answer], keeping);
            await world.asked('one');
            world.after(lasts - 1);
            await world.asked('one');
            expect([lasts, world.sent.length]).toEqual([lasts, 1]);
            world.after(1);
            expect(await world.asked('one')).toEqual(['one']);
            expect([lasts, world.sent.length]).toEqual([lasts, 2]);
        }
    });

    test('are asked for once more for one not held, no sooner than the least time', async () => {
        const world = new World([holding('one'), holding('two')]);
        await world.asked('one');
        world.after(29);
        for (const madeUp of ['a', 'b', 'two']) {
            expect(await world.asked(madeUp)).toBe('unknown_key');
        }
        expect(world.sent).toHaveLength(1);
        world.after(1);
        expect(await world.asked('two')).toEqual(['two']);
        world.after(29);
        expect(await world.asked('one')).toBe('unknown_key');
        expect(world.sent).toHaveLength(2);
        const soon = new World([holding('one'), holding('two')], { between: 5 });
        await soon.asked('one');
        soon.after(5);
        expect(await soon.asked('two')).toEqual(['two']);
    });

    test('are used while no other is had, and never past their last', async () => {
        const failed = { status: 500, headers: [], body: '' };
        const world = new World([holding('one'), undefined, failed, undefined, holding('one')], {
            last: 1000,
        });
        await world.asked('one');
        world.after(600);
        expect(await world.asked('one')).toEqual(['one']);
        expect(await world.asked('one')).toEqual(['one']);
        expect(await world.asked('two')).toBe('unanswered');
        expect(world.sent).toHaveLength(2);
        world.after(399);
        expect(await world.asked('one')).toEqual(['one']);
        expect(world.sent).toHaveLength(3);
        world.after(1);
        expect(await world.asked('one')).toBe('refused');
        expect(world.sent).toHaveLength(3);
        world.after(29);
        expect(await world.asked('one')).toBe('unanswered');
        world.after(30);
        expect(await world.asked('one')).toEqual(['one']);
        expect(world.sent).toHaveLength(5);
    });

    test('are fetched again past their last, and by a clock set back', async () => {
        const world = new World([holding('one'), holding('one'), holding('one')], { last: 60 });
        await world.asked('one');
        world.after(60);
        expect(await world.asked('one')).toEqual(['one']);
        world.after(-3600);
        expect(await world.asked('one')).toEqual(['one']);
        expect(world.sent).toHaveLength(3);
    });

    test('are left alone for the least time after a failure', async () => {
        const world = new World([undefined, holding('one')]);
        for (const kid of ['one', 'two', 'one']) {
            expect(await world.asked(kid)).toBe('unanswered');
        }
        expect(world.sent).toHaveLength(1);
        world.after(30);
        expect(await world.asked('one')).toEqual(['one']);
    });

    test('are given where they fit the algorithm alone', async () => {
        const world = new World([
            lasting(
                600,
                setOf(p256('shared'), ed25519('shared'), ed25519('sealing', { use: 'enc' }), {
                    kty: 'OKP',
                    crv: 'X25519',
                    kid: 'unread',
                    x: 'AA',
                }),
            ),
        ]);
        const given = await world.keys.key(world.send, world.clock, 'shared', 'Ed25519');
        expect(given.only()?.kind()).toBe('ed25519');
        expect(await world.asked('shared', 'EcdsaP256Sha256')).toEqual(['shared']);
        expect(await world.asked('sealing')).toBe('unfit_key');
        expect(await world.asked('unread')).toBe('unfit_key');
        expect(await world.asked(undefined)).toBe('unfit_key');
        // A key that is held and does not fit is asked for no more than one that does.
        world.after(30);
        expect(await world.asked('sealing')).toBe('unfit_key');
        expect(world.sent).toHaveLength(1);
        const alone = new World([holding('one')]);
        expect(await alone.asked(undefined)).toEqual(['one']);
        expect(await alone.asked(undefined, 'EcdsaP256Sha256')).toBe('unfit_key');
        const shared = new World([]);
        expect(await shared.asked('one', 'HmacSha256')).toBe('unfit_key');
        expect(shared.sent).toHaveLength(0);
    });

    test('are asked for by one request at a time', async () => {
        const world = new World([]);
        const answers: ((answer: HttpResponse) => void)[] = [];
        let sent = 0;
        const slow = () => {
            sent += 1;
            return new Promise<HttpResponse>((resolve) => {
                answers.push(resolve);
            });
        };
        const ask = (kid: string) => settled(world.keys.key(slow, world.clock, kid, 'Ed25519'));
        const first = [ask('one'), ask('one'), ask('two')];
        await Promise.resolve();
        expect(sent).toBe(1);
        answers[0]?.(holding('one'));
        expect(await Promise.all(first)).toEqual([['one'], ['one'], 'unknown_key']);
        expect(sent).toBe(1);
        // A key that is held is given while a stranger has the provider asked.
        world.after(30);
        const stranger = ask('made-up');
        expect(await ask('one')).toEqual(['one']);
        expect(sent).toBe(2);
        answers[1]?.(holding('one'));
        expect(await stranger).toBe('unknown_key');
    });

    test('are read within their bounds', async () => {
        const two = setOf(ed25519('one'), ed25519('two'));
        const of = async (limits: Limits, body: string) => {
            const world = new World([lasting(600, body)], { limits });
            return await world.keys.key(world.send, world.clock, 'one', 'Ed25519');
        };
        const limits = new Limits();
        expect((await of(limits.bytes(two.length).keys(2), two)).only()?.id()).toBe('one');
        expect(await rejected(of(limits.bytes(two.length - 1), two))).toMatchObject({
            kind: 'too_large',
            mostBytes: two.length - 1,
        });
        expect(await rejected(of(limits.keys(1), two))).toMatchObject({
            kind: 'too_large',
            mostBytes: undefined,
        });
        expect(await rejected(of(limits, '[]'))).toMatchObject({ kind: 'malformed' });
        const long = ' '.repeat(MOST_ANSWER_BYTES) + two;
        expect((await of(limits, long)).only()?.id()).toBe('one');
    });

    test('are refused by the status they are answered with', async () => {
        for (const [status, kind] of [
            [302, 'refused'],
            [404, 'refused'],
            [429, 'rate_limited'],
            [503, 'busy'],
        ] as const) {
            const world = new World([{ status, headers: [], body: setOf(ed25519('one')) }]);
            expect([status, await world.asked('one')]).toEqual([status, kind]);
        }
    });

    test('are asked for at the host their metadata names', async () => {
        const world = new World([holding('one')]);
        await world.asked('one');
        const [request] = world.sent;
        if (request === undefined) {
            throw new Error('nothing was sent');
        }
        expect([request.method, request.url.expose(), request.mostBytes]).toEqual([
            'GET',
            KEYS,
            256 * 1024,
        ]);
        expect(headerIn(request, 'accept')?.expose()).toBe(
            'application/jwk-set+json, application/json',
        );
        const led = (url: string) => misdirectedTo(request, SecretText.of(url))?.kind;
        expect(led('https://id.example/elsewhere')).toBeUndefined();
        expect(led('https://evil.example/keys')).toBe('unlisted');
        expect(led('http://id.example/keys')).toBe('plain');
        const local = new World([holding('one')], {}, 'http://[::1]:8080/keys');
        await local.asked('one');
        expect(local.sent.map((one) => misdirectedTo(one, one.url))).toEqual([undefined]);
    });

    test('are those of a checked issuer whose metadata says where they are', () => {
        const { keys } = new World([]);
        expect([keys.issuer, keys.jwksUri]).toEqual([ISSUER, KEYS]);
        const asked = `${KEYS}?set=1`;
        expect(new World([], {}, asked).keys.jwksUri).toBe(asked);
        const refused = (uri: string | undefined) => thrown(() => new ProviderKeys(metadata(uri)));
        expect(refused(undefined)).toMatchObject({ kind: 'malformed', endpoint: 'jwks_uri' });
        expect(refused('http://id.example/keys')).toMatchObject({
            kind: 'bad_url',
            fault: 'plain',
            endpoint: 'jwks_uri',
        });
        expect(refused('https://id..example/keys')).toMatchObject({
            kind: 'bad_url',
            fault: 'host',
            endpoint: 'jwks_uri',
        });
        const kept = (keeping: Keeping) => () => new ProviderKeys(metadata(KEYS), keeping);
        for (const time of [-1, Number.NaN]) {
            for (const keeping of [
                { least: time },
                { most: time },
                { last: time },
                { between: time },
            ]) {
                expect(kept(keeping)).toThrow('the times keys are kept by are not negative');
            }
        }
        expect(kept({ least: 0, most: 0, last: 0, between: 0 })).not.toThrow();
    });

    test("are found by a token's own header", async () => {
        const world = new World([holding('one')]);
        const of = (header: object) => {
            const written = base64url(new TextEncoder().encode(JSON.stringify(header)));
            return settled(world.keys.keyOf(world.send, world.clock, `${written}.e30.AA`));
        };
        for (const header of [
            { alg: 'none', kid: 'one' },
            { kid: 'one' },
            { alg: 'EdDSA', kid: 'one', crit: ['b64'] },
            { alg: 'EdDSA', kid: 1 },
        ]) {
            expect(await of(header)).toBe('malformed');
        }
        expect(world.sent).toHaveLength(0);
        expect(await of({ alg: 'EdDSA', kid: 'one' })).toEqual(['one']);
        expect(await of({ alg: 'EdDSA' })).toEqual(['one']);
        expect(await of({ alg: 'EdDSA', kid: 'two' })).toBe('unknown_key');
    });

    test('are refused in words of their own', () => {
        expect(new Failure('unanswered').message).toBe('nothing answered the request');
        expect(new Failure('unknown_key').message).toBe(
            'the provider publishes no key the token names',
        );
        expect(new Failure('unfit_key').message).toBe(
            'the provider publishes no key that fits how the token is signed',
        );
    });
});
