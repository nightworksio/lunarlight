// Tokens renewed before they end, as the Rust crate renews them: these hold each rule here.
import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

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
