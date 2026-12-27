import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { MOST_COMPACT_BYTES } from '@nightworksio/lunarlight-crypto';
import { type HttpRequest, type HttpResponse, exposedBody } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { kindOf, rejected, thrown } from '../../tools/thrown.ts';
import {
    type Asking,
    Client,
    Introspector,
    MOST_ANSWER_BYTES,
    type Refused,
} from '../src/index.ts';

const ENDPOINT = 'https://id.example/introspect';
const CLIENT = Client.post('notes-api', Secret.named('CLIENT_SECRET', 's3cr3t'));

/** An issuer that gives each answer once, an API that asks it, and a clock that starts at 1000. */
class World {
    readonly api: Introspector;
    readonly clock = new StoppedClock(new Date(1_000_000));
    readonly sent: HttpRequest[] = [];
    readonly #answers: (object | undefined)[];

    constructor(answers: readonly (object | undefined)[], asking?: Asking) {
        this.api = new Introspector(ENDPOINT, CLIENT, asking);
        this.#answers = [...answers];
    }

    readonly send = (request: HttpRequest): HttpResponse => {
        this.sent.push(request);
        const answer = this.#answers.shift();
        if (answer === undefined) {
            throw new Error('nothing answered');
        }
        return 'status' in answer
            ? (answer as HttpResponse)
            : { status: 200, headers: [], body: JSON.stringify(answer) };
    };

    after(milliseconds: number): void {
        this.clock.advance(milliseconds);
    }

    /** Whom `token` is about, or the kinds it is refused as, and why where it is unchecked. */
    async asked(token = 'opaque'): Promise<unknown> {
        try {
            const says = await this.api.check(this.send, this.clock, token);
            return says.subject ?? 'nobody';
        } catch (error) {
            const { kind, unchecked } = error as Refused;
            return unchecked === undefined ? [kind] : [kind, unchecked.kind];
        }
    }
}

/** What an API that asks `asking` makes of one token answered `answer` for. */
async function made(answer: object, asking?: Asking): Promise<unknown> {
    return await new World([answer], asking).asked();
}

describe('an opaque token', () => {
    test('is asked after as the client', async () => {
        const world = new World([{ active: true, sub: 'u1' }]);
        expect(await world.asked('a+b')).toBe('u1');
        const [request] = world.sent;
        expect(request?.method).toBe('POST');
        expect(request?.url.expose()).toBe(ENDPOINT);
        expect(request?.mostBytes).toBe(MOST_ANSWER_BYTES);
        expect(request === undefined ? '' : exposedBody(request)).toBe(
            'token=a%2Bb&token_type_hint=access_token&client_id=notes-api&client_secret=s3cr3t',
        );
    });

    test('is asked after at an endpoint that names its tenant in a query', async () => {
        const endpoint = `${ENDPOINT}?tenant=a`;
        const world = new World([{ active: true, sub: 'u1' }]);
        const api = new Introspector(endpoint, CLIENT);
        expect((await api.check(world.send, world.clock, 'opaque')).subject).toBe('u1');
        expect(world.sent.map(({ url }) => url.expose())).toEqual([endpoint]);
    });

    test('is shown without what its issuer leaves out', async () => {
        const world = new World([{ active: true }]);
        const says = await world.api.check(world.send, world.clock, 'opaque');
        expect(says.toJSON()).toEqual({
            issuer: null,
            audiences: [],
            clientId: null,
            scopes: [],
            expires: null,
            subject: '[REDACTED]',
        });
    });

    test('is taken only where its issuer says it is active', async () => {
        expect(await made({ active: true })).toBe('nobody');
        expect(await made({ active: true, iss: 'https://id.example' })).toBe('nobody');
        expect(await made({ active: false })).toEqual(['inactive']);
        for (const answer of [{}, { active: 'true' }, { active: null }, { active: true, sub: 1 }]) {
            expect([answer, await made(answer)]).toEqual([answer, ['unchecked', 'malformed']]);
        }
    });

    test('is not taken for being active alone where an issuer or an audience is named', async () => {
        const issuer = 'https://id.example';
        expect(await made({ active: true, iss: issuer }, { issuer })).toBe('nobody');
        expect(await made({ active: true }, { issuer })).toEqual(['wrong_issuer']);
        expect(await made({ active: true, iss: `${issuer}/` }, { issuer })).toEqual([
            'wrong_issuer',
        ]);
        const audiences = ['a', 'b'];
        expect(await made({ active: true, aud: ['c', 'b'] }, { audiences })).toBe('nobody');
        expect(await made({ active: true, aud: 'c' }, { audiences })).toEqual(['wrong_audience']);
        expect(await made({ active: true }, { audiences: ['a'] })).toEqual(['wrong_audience']);
    });

    test('is a bearer token, or is not taken as one', async () => {
        expect(await made({ active: true, token_type: 'BEARER' })).toBe('nobody');
        expect(await made({ active: true, token_type: 'DPoP' })).toEqual(['bound']);
        expect(await made({ active: true, cnf: {} })).toEqual(['bound']);
        expect(await made({ active: true, token_type: 'refresh_token' })).toEqual(['wrong_type']);
        expect(await made({ active: true, token_type: 1 })).toEqual(['unchecked', 'malformed']);
    });

    test('is held to the times its answer says, give or take the leeway', async () => {
        expect(await made({ active: true, exp: 940 })).toEqual(['expired']);
        expect(await made({ active: true, exp: 941 })).toBe('nobody');
        expect(await made({ active: true, exp: 940 }, { leeway: 61 })).toBe('nobody');
        expect(await made({ active: true, nbf: 1061 })).toEqual(['not_yet_valid']);
        expect(await made({ active: true, exp: 1000 }, { leeway: 0 })).toEqual(['expired']);
        expect(await made({ active: true, exp: 1001 }, { leeway: 0 })).toBe('nobody');
    });

    test('that is no bearer token is asked of nobody', async () => {
        const long = 'a'.repeat(MOST_COMPACT_BYTES + 1);
        const world = new World([{ active: true }]);
        for (const token of ['', 'a b', 'a\nb', 'é', long]) {
            expect(await world.asked(token)).toEqual(['malformed']);
        }
        expect(world.sent).toEqual([]);
        expect(await world.asked(long.slice(1))).toBe('nobody');
    });

    test('that does not start as the issuers do is asked of nobody', async () => {
        const world = new World(
            [
                { active: true, sub: 'one' },
                { active: true, sub: 'two' },
            ],
            {
                prefixes: ['nwt_', 'old-'],
            },
        );
        for (const token of ['opaque', 'nwt', 'NWT_a', 'a-nwt_b']) {
            expect(await world.asked(token)).toEqual(['malformed']);
        }
        expect(world.sent).toEqual([]);
        expect([await world.asked('nwt_a'), await world.asked('old-b')]).toEqual(['one', 'two']);
    });

    test('whose issuer does not answer is unchecked', async () => {
        const world = new World([
            undefined,
            { status: 401, headers: [], body: '{"error":"invalid_client"}' },
        ]);
        expect(await world.asked()).toEqual(['unchecked', 'unanswered']);
        expect(await world.asked()).toEqual(['unchecked', 'refused']);
    });

    test('that meets a fault that is no refusal hands it on', async () => {
        const fault = new TypeError('no time');
        let read = 0;
        const clock = {
            now: () => {
                read += 1;
                if (read === 2) {
                    throw fault;
                }
                return new Date(0);
            },
        };
        const world = new World([{ active: true }]);
        expect(await rejected(world.api.check(world.send, clock, 'opaque'))).toBe(fault);
    });
});

describe('an answer', () => {
    test('is kept for thirty seconds, or as long as it is told and five minutes at most', async () => {
        for (const [asking, lasts] of [
            [{}, 30_000],
            [{ keep: 5 }, 5000],
            [{ keep: 3600 }, 300_000],
        ] as const) {
            const world = new World(
                [
                    { active: true, sub: 'one' },
                    { active: true, sub: 'two' },
                ],
                asking,
            );
            expect(await world.asked()).toBe('one');
            world.after(lasts - 1);
            expect(await world.asked()).toBe('one');
            world.after(1);
            expect(await world.asked()).toBe('two');
        }
    });

    test('is not kept for no time, nor taken before it was answered', async () => {
        const answers = [
            { active: true, sub: 'one' },
            { active: true, sub: 'two' },
        ];
        const never = new World(answers, { keep: 0 });
        expect([await never.asked(), await never.asked()]).toEqual(['one', 'two']);
        const back = new World(answers);
        expect(await back.asked()).toBe('one');
        back.after(-1);
        expect(await back.asked()).toBe('two');
    });

    test('is never kept past the expiry of its token, the leeway not counted', async () => {
        const world = new World([{ active: true, sub: 'one', exp: 1010 }, { active: false }]);
        expect(await world.asked()).toBe('one');
        world.after(9999);
        expect(await world.asked()).toBe('one');
        world.after(1);
        expect(await world.asked()).toEqual(['inactive']);
    });

    test('is kept for its own token, and a refusal for its own', async () => {
        const world = new World([
            { active: true, sub: 'one' },
            { active: true, sub: 'two' },
            { active: false },
            { active: true, sub: 'three' },
        ]);
        const asked: unknown[] = [];
        for (const token of ['a', 'b', 'a', 'c', 'c', 'd']) {
            asked.push(await world.asked(token));
        }
        expect(asked).toEqual(['one', 'two', 'one', ['inactive'], ['inactive'], 'three']);
    });

    test('that refuses a token is kept for ten seconds, and no longer than another', async () => {
        for (const [asking, lasts] of [
            [{}, 10_000],
            [{ keep: 5 }, 5000],
            [{ keepRefused: 3 }, 3000],
            [{ keepRefused: 60 }, 10_000],
        ] as const) {
            const world = new World([{ active: false }, { active: true, sub: 'one' }], asking);
            expect(await world.asked()).toEqual(['inactive']);
            world.after(lasts - 1);
            expect(await world.asked()).toEqual(['inactive']);
            world.after(1);
            expect(await world.asked()).toBe('one');
        }
        const never = new World([{ active: false }, { active: true, sub: 'one' }], { keep: 0 });
        expect([await never.asked(), await never.asked()]).toEqual([['inactive'], 'one']);
        // What serves is kept all the same.
        const told = new World([{ active: false }, { active: true, sub: 'one' }], {
            keepRefused: 0,
        });
        expect([await told.asked(), await told.asked(), await told.asked()]).toEqual([
            ['inactive'],
            'one',
            'one',
        ]);
    });

    test('that refuses a token is kept only where it stays refused', async () => {
        const good = { active: true, sub: 'one' };
        const early = new World([{ active: true, nbf: 1061 }, good]);
        expect([await early.asked(), await early.asked()]).toEqual([['not_yet_valid'], 'one']);
        const unread = new World([{}, good]);
        expect([await unread.asked(), await unread.asked()]).toEqual([
            ['unchecked', 'malformed'],
            'one',
        ]);
        const meant = new World([{ active: true }, good], { audiences: ['a'] });
        expect([await meant.asked(), await meant.asked()]).toEqual([
            ['wrong_audience'],
            ['wrong_audience'],
        ]);
    });

    test('that refuses a token pushes out refusals alone', async () => {
        const refusals = Array.from({ length: Introspector.MOST_REFUSED + 2 }, () => ({
            active: false,
        }));
        const world = new World([{ active: true, sub: 'one' }, ...refusals]);
        await world.asked('good');
        for (let token = 0; token <= Introspector.MOST_REFUSED; token += 1) {
            await world.asked(`t${token}`);
        }
        expect(world.api.toJSON()).toMatchObject({ kept: 1, refused: Introspector.MOST_REFUSED });
        expect(await world.asked('good')).toBe('one');
        await world.asked('t1');
        expect(world.sent).toHaveLength(Introspector.MOST_REFUSED + 2);
        await world.asked('t0');
        expect(world.sent).toHaveLength(Introspector.MOST_REFUSED + 3);
    });

    test('that is the oldest is let go of where as many are kept as may be', async () => {
        const world = new World(
            Array.from({ length: Introspector.MOST_KEPT + 4 }, () => ({ active: true })),
        );
        await world.asked('t0');
        await world.asked('t1');
        world.after(30_000);
        // Asked again once it is due, it is younger than the one asked after it.
        await world.asked('t0');
        for (let token = 2; token < Introspector.MOST_KEPT; token += 1) {
            await world.asked(`t${token}`);
        }
        expect(world.sent).toHaveLength(Introspector.MOST_KEPT + 1);
        await world.asked('one-more');
        await world.asked('t0');
        expect(world.sent).toHaveLength(Introspector.MOST_KEPT + 2);
        await world.asked('two-more');
        await world.asked('two-more');
        expect(world.sent).toHaveLength(Introspector.MOST_KEPT + 3);
        await world.asked('t0');
        expect(world.sent).toHaveLength(Introspector.MOST_KEPT + 4);
        expect(world.api.toJSON()).toMatchObject({ kept: Introspector.MOST_KEPT });
    });
});

describe('an introspector', () => {
    test('asks an endpoint a credential may be sent to', async () => {
        const plain = 'http://id.example/introspect';
        expect(kindOf(() => new Introspector(plain, CLIENT))).toBe('bad_url');
        const allowed = new Introspector(plain, CLIENT, { allowingHttp: true });
        const world = new World([{ active: true, sub: 'u1' }]);
        expect((await allowed.check(world.send, world.clock, 't')).subject).toBe('u1');
        expect(world.sent.map((request) => request.url.expose())).toEqual([plain]);
    });

    test('takes no time that is negative or no number', () => {
        for (const asking of [
            { leeway: -1 },
            { keep: -1 },
            { keep: Number.NaN },
            { keepRefused: -1 },
        ]) {
            expect(thrown(() => new World([], asking))).toEqual(
                new RangeError('the times a token is held to are not negative'),
            );
        }
    });

    test('is shown with no credential and nothing it was answered', async () => {
        const world = new World([{ active: true, sub: 'u1', aud: 'notes', iss: 'i' }], {
            issuer: 'i',
            audiences: ['notes'],
        });
        await world.asked();
        expect(world.api.toJSON()).toEqual({
            endpoint: ENDPOINT,
            clientId: 'notes-api',
            issuer: 'i',
            audiences: ['notes'],
            prefixes: [],
            kept: 1,
            refused: 0,
        });
        expect(new Introspector(ENDPOINT, Client.unnamed()).toJSON()).toEqual({
            endpoint: ENDPOINT,
            clientId: null,
            issuer: null,
            audiences: [],
            prefixes: [],
            kept: 0,
            refused: 0,
        });
        expect(new Introspector(`${ENDPOINT}?key=given`, CLIENT).toJSON()).toMatchObject({
            endpoint: `${ENDPOINT}?[REDACTED]`,
        });
        const shown = inspect(world.api);
        expect(shown).toContain('Introspector {');
        expect(shown).not.toContain('s3cr3t');
        expect(shown).not.toContain('u1');
    });
});
