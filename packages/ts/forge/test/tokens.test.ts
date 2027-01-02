// Tokens renewed before they end, as the Rust crate renews them: these hold each rule here.
import { inspect } from 'node:util';

import { describe, expect, test, vi } from 'vitest';

import {
    type HttpRequest,
    HttpError,
    type HttpResponse,
    httpRequest,
    headerIn,
} from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { InstallationToken } from '../src/app.ts';
import { Api, Fixed, Lent, Moment, type Now, Token, type Tokens } from '../src/index.ts';
import { members, root } from '../src/read.ts';

/** A clock set by hand, at whole seconds since 1970. */
class At implements Now {
    second = 0;

    now(): Date {
        return new Date(this.second * 1000);
    }
}

/** A source that lends `t1`, `t2` and on, each lasting an hour from when it was lent by `clock`. */
class Hourly implements Tokens {
    lent = 0;
    readonly #clock: At;

    constructor(clock: At) {
        this.#clock = clock;
    }

    token(): Lent {
        this.lent += 1;
        const ends = Moment.of(new Date((this.#clock.second + 3600) * 1000));
        return Lent.until(Token.access(Secret.of(`t${String(this.lent)}`)), ends);
    }
}

/** A sender that answers each request `200`, and keeps each it was handed. */
function kept(): [HttpRequest[], (request: HttpRequest) => HttpResponse] {
    const sent: HttpRequest[] = [];
    return [
        sent,
        (request) => {
            sent.push(request);
            return { status: 200, headers: [], body: '{}' };
        },
    ];
}

/** The token a request carries, each header it may be in as it is written. */
function carried(request: HttpRequest): string[] {
    return ['Authorization', 'JOB-TOKEN'].flatMap((name) => {
        const held = headerIn(request, name);
        return held === undefined ? [] : [`${name}: ${held.expose()}`];
    });
}

describe('a token renewed', () => {
    test('is asked for again before it ends', async () => {
        const api = Api.github();
        const clock = new At();
        const tokens = new Hourly(clock);
        const [sent, send] = kept();
        const renewing = api.renewing(send, tokens, clock);
        const asked = async (second: number): Promise<void> => {
            clock.second = second;
            await renewing.send(api.request('GET', `${api.base()}/rate_limit`));
        };
        await asked(0);
        await asked(3000);
        expect(tokens.lent).toBe(1);
        // Five minutes before its end, the next is asked for.
        await asked(3300);
        expect(tokens.lent).toBe(2);
        await asked(3301);
        expect(tokens.lent).toBe(2);
        expect(sent.map(carried)).toEqual([
            ['Authorization: Bearer t1'],
            ['Authorization: Bearer t1'],
            ['Authorization: Bearer t2'],
            ['Authorization: Bearer t2'],
        ]);
        expect(JSON.stringify(renewing)).toBe(
            '{"forge":"github","origin":"https://api.github.com","before":300}',
        );
        expect(inspect(renewing)).not.toContain('t2');
    });

    test('of a bound of its own, or forgotten, is asked for at once', async () => {
        const api = Api.github();
        const clock = new At();
        const tokens = new Hourly(clock);
        const [, send] = kept();
        const asked = (renewing: ReturnType<Api['renewing']>): Promise<HttpResponse> =>
            renewing.send(api.request('GET', `${api.base()}/rate_limit`));
        const bound = api.renewing(send, tokens, clock).renewedBefore(3600);
        // The first token ends within the hour it lasts; the second does not.
        await asked(bound);
        await asked(bound);
        expect(tokens.lent).toBe(2);
        const renewing = api.renewing(send, tokens, clock);
        await asked(renewing);
        expect(tokens.lent).toBe(3);
        await asked(renewing);
        expect(tokens.lent).toBe(3);
        renewing.forget();
        await asked(renewing);
        expect(tokens.lent).toBe(4);
        clock.second = 3299;
        await asked(api.renewing(send, tokens, clock).renewedBefore(0));
        expect(tokens.lent).toBe(5);
    });

    test('is sent to each forge as it takes one', async () => {
        for (const [api, token, written] of [
            [Api.gitlab(), Token.job(Secret.of('j0b')), 'JOB-TOKEN: j0b'],
            [Api.gitlab(), Token.access(Secret.of('t0ken')), 'Authorization: Bearer t0ken'],
            [Api.codeberg(), Token.access(Secret.of('t0ken')), 'Authorization: token t0ken'],
            [Api.github(), Token.job(Secret.of('j0b')), 'Authorization: Bearer j0b'],
        ] as const) {
            const [sent, send] = kept();
            const renewing = api.renewing(send, new Fixed(token), new At());
            await renewing.send(api.request('GET', `${api.base()}/version`));
            expect(sent.map(carried)).toEqual([[written]]);
        }
    });

    test('leaves a request with a credential of its own as it is', async () => {
        for (const [api, token, own] of [
            [Api.github(), Token.access(Secret.of('ghs_old')), 'Authorization: Bearer ghs_old'],
            [Api.gitlab(), Token.job(Secret.of('j0b')), 'JOB-TOKEN: j0b'],
        ] as const) {
            const clock = new At();
            const tokens = new Hourly(clock);
            const [sent, send] = kept();
            const renewing = api.renewing(send, tokens, clock);
            const given = api.token(token);
            await renewing.send(given.request('DELETE', `${api.base()}/installation/token`));
            expect(sent.map(carried)).toEqual([[own]]);
            expect(tokens.lent).toBe(0);
        }
    });

    test('is sent to no host it is not bound to', async () => {
        const api = Api.github();
        const [sent, send] = kept();
        const bound = Secret.of('t0ken').onlyTo(['objects.example']);
        const renewing = api.renewing(send, new Fixed(Token.access(bound)), new At());
        const failed = await renewing.send(api.request('GET', `${api.base()}/user`)).then(
            () => undefined,
            (error: unknown) => error,
        );
        expect(failed).toBeInstanceOf(HttpError);
        expect((failed as HttpError).kind).toBe('refused');
        expect(sent).toEqual([]);
    });

    test('is carried by no request to another origin', async () => {
        const api = Api.github();
        const clock = new At();
        const tokens = new Hourly(clock);
        const [sent, send] = kept();
        const renewing = api.renewing(send, tokens, clock);
        await renewing.send(
            httpRequest({ method: 'GET', url: SecretText.of('https://objects.example/a') }),
        );
        expect(sent.map(carried)).toEqual([[]]);
        expect(tokens.lent).toBe(0);
    });

    test('sends no request where no token was lent', async () => {
        const api = Api.github();
        const [sent, send] = kept();
        const refusing: Tokens = {
            token: () => Promise.reject(new Error('no token today')),
        };
        for (const tokens of [refusing, new Fixed(Token.access(Secret.of('t\n')))]) {
            const renewing = api.renewing(send, tokens, new At());
            const asked = renewing.send(api.request('GET', `${api.base()}/rate_limit`));
            const failed = await asked.then(
                () => undefined,
                (error: unknown) => error,
            );
            expect(failed).toBeInstanceOf(HttpError);
            expect((failed as HttpError).kind).toBe('unconnected');
            expect((failed as HttpError).reason).toContain('no token was lent for it');
            expect((failed as HttpError).reason).not.toContain('t\n');
        }
        expect(sent).toEqual([]);
    });

    test('whose asking is cut with the request that began it is asked for by the one that waits', async () => {
        const [sent, send] = kept();
        const clock = new At();
        const hourly = new Hourly(clock);
        let asked = 0;
        const tokens: Tokens = {
            token: () => {
                asked += 1;
                return asked === 1 ? new Promise<Lent>(() => undefined) : hourly.token();
            },
        };
        const api = Api.github();
        const renewing = api.renewing(send, tokens, clock);
        const get = () => renewing.send(api.request('GET', `${api.base()}/rate_limit`));
        // What the runtime does where the request that asked is cut: its promise is rejected, and
        // nothing that would have followed the asking is run.
        let cut: (why: Error) => void = () => undefined;
        const gone = new Promise<never>((_, reject) => {
            cut = reject;
        });
        const spied = vi.spyOn(Promise.prototype, 'finally').mockReturnValueOnce(gone);
        const first = get();
        spied.mockRestore();
        const both = Promise.allSettled([first, get()]);
        cut(new Error('created by a request that has since ended'));
        const [began, waited] = await both;
        expect([began.status, waited.status, asked]).toEqual(['rejected', 'fulfilled', 2]);
        expect(sent.map(carried)).toEqual([['Authorization: Bearer t1']]);
    });

    test('of an installation is lent until it expires', () => {
        const lent = Lent.lasting(Token.access(Secret.of('t')));
        expect(lent.ends()).toBeUndefined();
        expect(lent.token().job).toBe(false);
        const ends = Moment.of(new Date(3_600_000));
        expect(Lent.until(Token.job(Secret.of('t')), ends).ends()).toBe(ends);
        const installed = new InstallationToken(
            members(root('{"token": "ghs_t", "expires_at": "1970-01-01T01:00:00Z"}')),
        );
        const from = Lent.installed(installed);
        expect(from.token().job).toBe(false);
        expect(from.token().secret.expose()).toBe('ghs_t');
        expect(from.ends()?.epochNanoseconds).toBe(3_600_000_000_000n);
        expect(inspect(lent)).not.toContain("'t'");
    });
});

/** A sender that answers each request the next of `statuses`, and keeps each it was handed. */
function answering(
    ...statuses: number[]
): [HttpRequest[], (request: HttpRequest) => Promise<HttpResponse>] {
    const sent: HttpRequest[] = [];
    return [
        sent,
        (request) => {
            const status = statuses[sent.length] ?? 500;
            sent.push(request);
            return Promise.resolve({ status, headers: [], body: '{}' });
        },
    ];
}

/** What `renewing` answers a request with. */
async function statusOf(renewing: ReturnType<Api['renewing']>): Promise<number> {
    const api = Api.github();
    return (await renewing.send(api.request('GET', `${api.base()}/rate_limit`))).status;
}

describe('a token refused', () => {
    test('is asked for anew once, and the request sent once more', async () => {
        const clock = new At();
        const tokens = new Hourly(clock);
        const [sent, send] = answering(401, 200, 401, 403);
        const renewing = Api.github().renewing(send, tokens, clock);
        expect(await statusOf(renewing)).toBe(200);
        expect(tokens.lent).toBe(2);
        // The new one was taken, so it is asked for again where it is refused.
        expect(await statusOf(renewing)).toBe(403);
        expect(tokens.lent).toBe(3);
        expect(sent.map(carried)).toEqual([
            ['Authorization: Bearer t1'],
            ['Authorization: Bearer t2'],
            ['Authorization: Bearer t2'],
            ['Authorization: Bearer t3'],
        ]);
    });

    test('sends a write once more after a 401, and after nothing else', async () => {
        const api = Api.github();
        const clock = new At();
        for (const [statuses, bodies] of [
            [
                [401, 201],
                ['a body', 'a body'],
            ],
            [[403], ['a body']],
            [[407], ['a body']],
            [[500], ['a body']],
            [[504], ['a body']],
        ] as const) {
            const [sent, send] = answering(...statuses);
            const renewing = api.renewing(send, new Hourly(clock), clock);
            await renewing.send(api.request('POST', `${api.base()}/rate_limit`, 'a body'));
            expect(sent.map(({ body }) => body)).toEqual(bodies);
        }
        let asked = 0;
        const broken = api.renewing(
            () => {
                asked += 1;
                return Promise.reject(new Error('hung up'));
            },
            new Hourly(clock),
            clock,
        );
        const failed = broken.send(api.request('POST', `${api.base()}/rate_limit`, 'a body'));
        await expect(failed).rejects.toThrow('hung up');
        expect(asked).toBe(1);
    });

    test('for what is not of the token makes no tokens without end', async () => {
        const clock = new At();
        const tokens = new Hourly(clock);
        const [sent, send] = answering(401, 401, 401, 401, 200, 401, 200);
        const renewing = Api.github().renewing(send, tokens, clock);
        for (const [status, lent, requests] of [
            [401, 2, 2],
            [401, 2, 3],
            [401, 2, 4],
            [200, 2, 5],
            [200, 3, 7],
        ]) {
            expect(await statusOf(renewing)).toBe(status);
            expect([tokens.lent, sent.length]).toEqual([lent, requests]);
        }
    });

    test('is not sent again where it is lent again, nor held where there is no other', async () => {
        const [sent, send] = answering(401);
        const fixed = new Fixed(Token.access(Secret.of('t0ken')));
        expect(await statusOf(Api.github().renewing(send, fixed, new At()))).toBe(401);
        expect(sent).toHaveLength(1);
        const clock = new At();
        const hourly = new Hourly(clock);
        const once: Tokens = {
            token: () =>
                hourly.lent === 0 ? hourly.token() : Promise.reject(new Error('no other')),
        };
        const [, refusing] = answering(401, 200);
        const renewing = Api.github().renewing(refusing, once, clock);
        expect(await statusOf(renewing)).toBe(401);
        await expect(statusOf(renewing)).rejects.toMatchObject({ kind: 'unconnected' });
    });

    test('of another kind is another, though its text is the same', async () => {
        const secret = Secret.of('t0ken');
        const lent = [Lent.lasting(Token.job(secret)), Lent.lasting(Token.access(secret))];
        const tokens: Tokens = { token: () => lent.shift() ?? Promise.reject(new Error('none')) };
        const api = Api.gitlab();
        const [sent, send] = answering(401, 200);
        const answered = await api
            .renewing(send, tokens, new At())
            .send(api.request('GET', `${api.base()}/version`));
        expect(answered.status).toBe(200);
        expect(sent.map(carried)).toEqual([['JOB-TOKEN: t0ken'], ['Authorization: Bearer t0ken']]);
    });

    test('by several requests at once is asked for once, as one several need is', async () => {
        const clock = new At();
        const tokens = new Hourly(clock);
        const [sent, send] = answering(401, 401, 200, 200);
        const renewing = Api.github().renewing(send, tokens, clock);
        expect(await Promise.all([statusOf(renewing), statusOf(renewing)])).toEqual([200, 200]);
        expect([tokens.lent, sent.length]).toEqual([2, 4]);
        // A refusal is each one's answer, and the next asks again.
        let asked = 0;
        const none: Tokens = {
            token: () => {
                asked += 1;
                return Promise.reject(new Error('none'));
            },
        };
        const refusing = Api.github().renewing(send, none, clock);
        const both = await Promise.allSettled([statusOf(refusing), statusOf(refusing)]);
        expect(both.map(({ status }) => status)).toEqual(['rejected', 'rejected']);
        expect(asked).toBe(1);
        await expect(statusOf(refusing)).rejects.toThrow();
        expect(asked).toBe(2);
    });
});
