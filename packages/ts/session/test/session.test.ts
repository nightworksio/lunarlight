// The id, its key, the limits and the cross-site check, as the crate's own tests hold them.
import { inspect } from 'node:util';

import { codes } from '@nightworksio/lunarlight-problem';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    ABSOLUTE,
    CrossSite,
    Form,
    FormToken,
    ID_BYTES,
    IDLE,
    KEY_PREFIX,
    KINDS,
    Limits,
    SessionError,
    SessionId,
    SessionKey,
    holds,
    refused,
    says,
} from '../src/index.ts';

/** The time `seconds` after the sign-in. */
const at = (seconds: number) => new Date(1_800_000_000_000 + seconds * 1000);

test('an id is 32 drawn bytes in base64url, and never prints', () => {
    const id = SessionId.draw((bytes) => {
        bytes.fill(0xfb);
    });
    expect(id.expose()).toBe(`${'-_v7'.repeat(10)}-_s`);
    expect(String(id)).toBe('[REDACTED]');
    expect(JSON.stringify({ id })).toBe('{"id":"[REDACTED]"}');
    expect(inspect(id)).toBe('[REDACTED]');
    expect(SessionId.draw().expose()).not.toBe(SessionId.draw().expose());
    // The bytes the id was drawn from are wiped once it is written.
    const handed: Uint8Array[] = [];
    SessionId.draw((bytes) => {
        handed.push(bytes);
        bytes.fill(0xfb);
    });
    expect(handed.map((bytes) => [...bytes])).toEqual([new Array<number>(ID_BYTES).fill(0)]);
    expect(() =>
        SessionId.draw(() => {
            throw new Error('no entropy');
        }),
    ).toThrow(new SessionError('unrandom', 'Error: no entropy'));
});

test('a key is the id’s SHA-256, written one way', () => {
    const id = SessionId.draw();
    const key = id.key();
    expect(key.equals(SessionKey.of(id.expose()))).toBe(true);
    const written = key.toString();
    expect(written).toBe(`${KEY_PREFIX}${key.hex()}`);
    expect(SessionKey.read(written).equals(key)).toBe(true);
    expect(JSON.stringify({ key })).toBe(JSON.stringify({ key: written }));
    expect(inspect(key, { breakLength: Infinity })).toBe(`SessionKey { key: '${written}' }`);
    expect(SessionKey.of('another').equals(key)).toBe(false);
    for (const unread of [
        written.toUpperCase(),
        KEY_PREFIX + key.hex().toUpperCase(),
        key.hex(),
        `sha512:${key.hex()}`,
        written.slice(0, -1),
        written.slice(0, -2),
        `${written}0`,
        `${written}00`,
    ]) {
        expect(() => SessionKey.read(unread)).toThrow(expect.objectContaining({ kind: 'bad_key' }));
    }
});

test('a session is touched about once a minute, idle when left, and expired first', () => {
    const limits = Limits.of();
    expect([limits.mostIdle(), limits.mostAbsolute()]).toEqual([IDLE, ABSOLUTE]);
    const stands = (seen: number, now: number) => limits.standing(at(0), at(seen), at(now));
    expect(stands(0, 59)).toBe('live');
    expect(stands(0, 60)).toBe('touch');
    expect(stands(0, 7_200)).toBe('idle');
    expect(stands(86_399, 86_400)).toBe('expired');
    const short = limits.idle(90);
    expect(short.standing(at(0), at(0), at(45))).toBe('touch');
    expect(limits.left(at(0), at(86_000))).toBe(400);
    expect(limits.left(at(0), at(90_000))).toBe(0);
    // Each time is read to its whole second, rounded down, before 1970 as after it.
    expect(stands(0, 59.999)).toBe('live');
    expect(stands(0.999, 60)).toBe('touch');
    const early = (millis: number) => new Date(millis);
    expect(limits.left(early(-500), early(0))).toBe(86_399);
    expect(limits.standing(early(-500), early(-500), early(59_000))).toBe('touch');
    expect([holds('live'), holds('touch'), holds('idle'), holds('expired')]).toEqual([
        true,
        true,
        false,
        false,
    ]);
    // Each sum is exact past 2^53, where adding numbers would round 2^53 + 1 down to 2^53.
    const far = Limits.of().absolute(Number.MAX_SAFE_INTEGER);
    expect(far.left(at(3), at(0))).toBe(9_007_199_254_740_994);
    expect(far.standing(at(3), at(3), at(0))).toBe('live');
    expect(Limits.of().absolute(0).standing(at(0), at(0), at(0))).toBe('expired');
    // The first and the last instant there is are times as any other.
    const [first, last] = [early(-377_705_023_201_000), early(253_402_207_200_999)];
    expect(limits.left(first, last)).toBe(0);
    expect(limits.standing(last, last, first)).toBe('live');
    expect(limits.idle(0).mostIdle()).toBe(0);
    expect(limits.absolute(0).mostAbsolute()).toBe(0);
    // Each time and each lifetime the caller hands is named where it is refused.
    for (const [refusing, said] of [
        [() => limits.idle(1.5), 'an idle time is no whole number of seconds'],
        [() => limits.absolute(0.5), 'a lifetime is no whole number of seconds'],
        [() => limits.idle(-1), 'an idle time is no shorter than none'],
        [() => limits.absolute(-1), 'a lifetime is no shorter than none'],
    ] as const) {
        expect(refusing).toThrow(new RangeError(said));
    }
    for (const none of [Number.NaN, 253_402_207_201_000, -377_705_023_201_001].map(early)) {
        for (const [refusing, said] of [
            [() => limits.standing(none, at(0), at(0)), 'a sign-in is no instant'],
            [() => limits.standing(at(0), none, at(0)), 'a last use is no instant'],
            [() => limits.standing(at(0), at(0), none), 'the time is no instant'],
            [() => limits.left(none, at(0)), 'a sign-in is no instant'],
            [() => limits.left(at(0), none), 'the time is no instant'],
        ] as const) {
            expect(refusing).toThrow(new RangeError(said));
        }
    }
    // A count of seconds, which a store may hold, is no date, and never read as one.
    const counted = 1_800_000_000 as unknown as Date;
    expect(() => limits.standing(counted, counted, counted)).toThrow(TypeError);
    expect(() => limits.left(counted, counted)).toThrow(TypeError);
});

test('the browser says where a request was sent from, and a form token decides the rest', () => {
    const site = CrossSite.of(['https://notes.example', 'https://www.notes.example:8443/']);
    expect(site.origins()).toEqual(['https://notes.example', 'https://www.notes.example:8443']);
    expect(site.sent('GET', 'cross-site', 'https://evil.example')).toBe('own');
    expect(site.sent('get', 'cross-site', null)).toBe('elsewhere');
    expect(site.sent('POST', 'same-site', 'https://NOTES.example:443')).toBe('own');
    expect(site.sent('POST', undefined, ['https://notes.example', 'https://notes.example'])).toBe(
        'elsewhere',
    );
    expect(site.sent('POST', [], [])).toBe('unsaid');
    expect(site.sent('POST', 'same-origin\u007f', null)).toBe('elsewhere');
    const expected = new Secret('form-token');
    expect(site.check('POST', null, null, new Form(expected, 'form-token'))).toBe('unsaid');
    expect(site.check('POST', null, null, new Form(expected, new Secret('form-token')))).toBe(
        'unsaid',
    );
    for (const presented of [undefined, '']) {
        expect(() => site.check('POST', null, null, new Form(new Secret(''), presented))).toThrow(
            expect.objectContaining({ kind: 'form_token' }),
        );
    }
    expect(() => site.check('POST', null, null, new Form(expected))).toThrow(
        expect.objectContaining({ kind: 'form_token' }),
    );
    expect(() => site.check('POST', 'cross-site', null)).toThrow(
        expect.objectContaining({ kind: 'cross_origin' }),
    );
    expect(() => CrossSite.of(['notes.example'])).toThrow(
        expect.objectContaining({ kind: 'bad_origin' }),
    );
});

test('a form token is drawn as an id is, and never prints', () => {
    const token = FormToken.draw((bytes) => {
        bytes.fill(0xfb);
    });
    expect(token.expose()).toBe(`${'-_v7'.repeat(10)}-_s`);
    expect(String(token)).toBe('[REDACTED]');
    expect(JSON.stringify({ token })).toBe('{"token":"[REDACTED]"}');
    expect(inspect(token)).not.toContain('-_v7');
    expect(() =>
        FormToken.draw(() => {
            throw new Error('no bytes');
        }),
    ).toThrow(expect.objectContaining({ kind: 'unrandom' }));
    const kept = FormToken.kept(token.expose());
    expect(kept.form(token.expose()).holds()).toBe(true);
    expect(kept.form('another').holds()).toBe(false);
    expect(kept.form().holds()).toBe(false);
    expect(FormToken.kept('').form('').holds()).toBe(false);
    expect(ID_BYTES).toBe(32);
});

test('a form prints neither token', () => {
    const expected = new Secret('form-token');
    const carried = new Form(expected, 'form-tokem');
    expect(JSON.stringify(carried)).toBe('{"expected":"[REDACTED]","presented":"[REDACTED]"}');
    expect(inspect(carried)).not.toContain('form-tok');
    expect(inspect(carried)).toContain('Form');
    expect(JSON.stringify(new Form(expected))).toBe('{"expected":"[REDACTED]","presented":null}');
    expect(JSON.stringify(new Form(expected, null))).toContain('"presented":null');
});

test('each kind explains itself as the crate does', () => {
    const { SESSION: code } = codes('https://acme.example/errors', {
        SESSION: { code: 'ACME-5', status: 403, title: 'Session', docs: 'Sign in again.' },
    });
    const refusedHere = 'Nothing the request asked for was done.';
    const unmade = 'No session was begun, found or checked.';
    const explained: Record<string, readonly [string, string, string]> = {
        cross_origin: [
            "Another site's page sent the request.",
            refusedHere,
            "Send it again from the application's own page.",
        ],
        form_token: [
            "The request does not carry its form's token.",
            refusedHere,
            'Reload the page and send the form again.',
        ],
        bad_key: [
            "A session's kept key is not written as one.",
            unmade,
            "Keep it as `sha256:` and the 64 lowercase hex digits of the id's SHA-256.",
        ],
        bad_origin: [
            'An origin the application names as its own is not one.',
            unmade,
            'Name each origin as a browser does, such as `https://notes.example`.',
        ],
        unrandom: [
            'No random bytes could be drawn.',
            unmade,
            'Check that the host has a source of random bytes; no id is made from a weaker one.',
        ],
    };
    expect(Object.keys(explained)).toEqual(KINDS);
    for (const kind of KINDS) {
        const problem = new SessionError(kind).explain(code);
        expect([problem.what, problem.means, problem.todo], kind).toEqual(explained[kind]);
        expect(problem.detail).toBe(says(kind));
        expect(problem.detailSaid?.id, kind).toBe(new SessionError(kind).said.id);
        const group = refused(kind) ? 'refused' : 'unmade';
        // Missing random bytes are said as every package says them.
        const unrandom = kind === 'unrandom';
        expect(problem.detailSaid?.id).toBe(
            unrandom ? 'said.refused.unrandom' : `session.${group}.${kind}`,
        );
        const ids = [problem.said?.what.id, problem.said?.means.id, problem.said?.todo.id];
        expect(ids, kind).toEqual([
            unrandom ? 'said.explained.unrandom' : `session.explained.${kind}.what`,
            `session.explained.${group}`,
            `session.explained.${kind}.todo`,
        ]);
    }
});

test('an error is named, and says its kind and what caused it', () => {
    const plain = new SessionError('bad_key');
    expect([plain.name, plain.message]).toEqual(['SessionError', says('bad_key')]);
    const caused = new SessionError('unrandom', 'Error: no entropy');
    expect(caused.message).toBe(`${says('unrandom')}: Error: no entropy`);
    expect(JSON.stringify(caused.said)).toBe(
        '{"id":"said.unrandom.thrown","arguments":{"reason":null}}',
    );
});
