// What the package hands a module and how it reads the answers, with a module of its own making that
// answers with the package's own code: every vector minted, read and checked through it, and the
// module's refusals read as the package's.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Fault } from '@nightworksio/lunarlight-handoff';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import {
    EARLIEST_TIMESTAMP_MILLIS,
    LATEST_TIMESTAMP_MILLIS,
} from '@nightworksio/lunarlight-shared';
import { afterEach, expect, test, vi } from 'vitest';

import { counted, reaching } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import {
    Codes,
    Hash,
    Keys,
    Signing,
    Token,
    TokenError,
    Totp,
    useWasm,
    whyNot,
} from '../src/index.ts';
import { VERSION } from '../src/wasm.ts';
import { answer } from './answer.ts';
import { handing } from './cases.ts';
import { type Fake, fake } from './fake.ts';

const KEY = SharedKey.of(new SecretBytes(new Uint8Array(32).fill(7), 'KEY'));
const NOW = new StoppedClock(new Date(1_800_000_000_000));

afterEach(async () => {
    await useWasm(undefined);
});

/** The functions the package asks of the module, each handed its secrets last. */
const LENDING = [
    'tokenMint',
    'tokenRead',
    'tokenHash',
    'codeMint',
    'codeKept',
    'codeHolds',
    'totpCode',
    'totpCheck',
] as const;

/** `module`, which keeps each request it is handed and the secrets handed beside it. */
function keeping(module: Fake): { module: Fake; handed: [string, string, unknown][] } {
    const handed: [string, string, unknown][] = [];
    const kept = { ...module };
    for (const name of LENDING) {
        const call = module[name] as (...args: unknown[]) => unknown;
        Object.assign(kept, {
            [name]: (...args: unknown[]) => {
                handed.push([name, String(args[0]), args.at(-1)]);
                return call(...args);
            },
        });
    }
    return { module: kept, handed };
}

/** Every place a secret is named at in `value`, a request as JSON reads it. */
function places(value: unknown): number[] {
    if (typeof value !== 'object' || value === null) {
        return [];
    }
    const named = (value as { secret?: unknown }).secret;
    return typeof named === 'number' ? [named] : Object.values(value).flatMap(places);
}

/** A module that throws `thrown` from every call. */
function throwing(thrown: unknown) {
    const fails = (): never => {
        throw thrown;
    };
    return {
        ...fake(),
        tokenMint: fails,
        tokenRead: fails,
        tokenRandom: fails,
        tokenHash: fails,
        codeMint: fails,
        codeKept: fails,
        codeHolds: fails,
        totpCode: fails,
        totpCheck: fails,
    };
}

test('every vector is answered through the module, and each reaches it', async () => {
    const { module, handed } = keeping(fake());
    const count = counted({ ...module });
    expect(await useWasm(count.module)).toBe(true);
    expect(whyNot()).toBeUndefined();
    const all = handing();
    expect(all.length).toBeGreaterThan(100);
    expect(await failures(all, reaching(count, answer))).toEqual([]);
    // What is handed beside a request is what it names, each once, and nothing else.
    expect(new Set(handed.map(([name]) => name))).toEqual(new Set(LENDING));
    for (const [, request, secrets] of handed) {
        const named = places(JSON.parse(request)).sort((one, other) => one - other);
        expect(named, request).toEqual([...(secrets as string[]).keys()]);
    }
});

test('a token the module names where it handed none is its fault, never a token', async () => {
    const answered = { json: JSON.stringify({ token: { secret: 1 }, hash: 'x' }), secrets: ['t'] };
    expect(await useWasm({ ...fake(), tokenRandom: () => answered })).toBe(true);
    expect(() => Token.random()).toThrow(Fault);
});

test('the version is the one of the package', () => {
    const manifest = JSON.parse(
        readFileSync(join(import.meta.dirname, '../package.json'), 'utf8'),
    ) as { version: string };
    expect(VERSION).toBe(manifest.version);
});

test('a module without any one of the functions the package asks of it is refused', async () => {
    for (const name of [...LENDING, 'tokenRandom']) {
        expect(await useWasm({ ...fake(), [name]: undefined })).toBe(false);
        expect(whyNot()).toBe(
            `the module exports no ${name}: it is not started, or was built without token`,
        );
    }
});

test('the bytes drawn for the module and a key lent to it are wiped once it answers', async () => {
    const module = fake();
    const handed: Uint8Array[] = [];
    expect(
        await useWasm({
            ...module,
            codeMint: (request: string, random: Uint8Array, secrets: string[]) => {
                handed.push(random);
                return module.codeMint(request, random, secrets);
            },
        }),
    ).toBe(true);
    const drawn: Uint8Array[] = [];
    const exposed = vi.spyOn(SharedKey.prototype, 'exposeBytes');
    await Codes.of(KEY).mint('sign-in', 'ada', (bytes) => {
        drawn.push(bytes);
        bytes.fill(5);
    });
    expect(exposed).toHaveBeenCalled();
    for (const { value } of exposed.mock.results) {
        expect([...(value as Uint8Array)]).toEqual(new Array<number>(32).fill(0));
    }
    exposed.mockRestore();
    expect(drawn.length).toBeGreaterThan(0);
    expect(handed).toHaveLength(1);
    for (const bytes of [...drawn, ...handed]) {
        expect(bytes.length).toBeGreaterThan(0);
        expect([...bytes]).toEqual(new Array<number>(bytes.length).fill(0));
    }
    let given = new Uint8Array();
    const token = Token.random((into) => {
        into.fill(9);
        given = into;
    });
    expect(token.expose()).toBe('CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk');
    expect([...given]).toEqual(new Array<number>(32).fill(0));
});

test('a module of another version is refused, and the own code answers', async () => {
    expect(await useWasm(fake('0.0.0-other'))).toBe(false);
    expect(whyNot()).toContain('0.0.0-other');
    const minted = await Signing.hmac('k1', KEY).mint(NOW, { purpose: 'invite', lasts: 60 });
    expect(minted.token.expose()).toMatch(/^eyJ[\w-]+\.eyJ[\w-]+\.[\w-]{43}$/u);
});

test('what no token lasts and no clock reads is handed as what the module refuses', async () => {
    const module = fake();
    expect(await useWasm(module)).toBe(true);
    const signing = Signing.hmac('k1', KEY);
    await expect(signing.mint(NOW, { purpose: 'invite', lasts: Number.NaN })).rejects.toThrow(
        new TokenError('bad_lasts'),
    );
    for (const lasts of [-5, Infinity]) {
        await expect(signing.mint(NOW, { purpose: 'invite', lasts })).rejects.toThrow(
            new TokenError('bad_lasts'),
        );
    }
    const never = { now: () => new Date(Number.NaN) };
    await expect(signing.mint(never, { purpose: 'invite', lasts: 60 })).rejects.toThrow(
        new TokenError('bad_time'),
    );
    const failing = () => {
        throw new Error('no random');
    };
    await expect(signing.mint(NOW, { purpose: 'invite', lasts: 60 }, failing)).rejects.toThrow(
        new TokenError('unrandom'),
    );
    expect(() => Token.random(failing)).toThrow(new TokenError('unrandom'));
    const codes = Codes.of(KEY);
    await expect(codes.mint('sign-in', 'ada', failing)).rejects.toThrow(new TokenError('unrandom'));
    expect(module.asked).toHaveLength(6);
    // Each lasts as long as no token does: none.
    expect(module.asked.slice(0, 3).map((asked) => (asked as { lasts: unknown }).lasts)).toEqual([
        0, 0, 0,
    ]);
});

test('a moment no timestamp of the crate holds is handed as one that answers as the own code does', async () => {
    const signing = Signing.hmac('k1', KEY);
    const keys = Keys.none().hmac('k1', KEY);
    const totp = Totp.fromBase32('GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ');
    const token = (await signing.mint(NOW, { purpose: 'invite', lasts: 60 })).token.expose();
    const code = (await totp.code(1)).expose();
    const answers = async () => {
        const told: unknown[] = [];
        for (const at of [Number.NaN, 8.64e15, LATEST_TIMESTAMP_MILLIS, -8.64e15]) {
            const clock = { now: () => new Date(at) };
            for (const call of [
                () => signing.mint(clock, { purpose: 'invite', lasts: 60 }),
                () => keys.read(clock, token, { purpose: 'invite' }),
                () => totp.check(clock, code),
            ]) {
                told.push(await call().catch((error: unknown) => (error as TokenError).kind));
            }
        }
        return told;
    };
    const own = await answers();
    expect(own).toEqual(
        ['expired', 'expired', 'expired', 'not_yet_valid'].flatMap((read) => [
            'bad_time',
            read,
            undefined,
        ]),
    );
    const module = fake();
    expect(await useWasm(module)).toBe(true);
    expect(await answers()).toEqual(own);
    const last = { milliseconds: LATEST_TIMESTAMP_MILLIS };
    const first = { milliseconds: EARLIEST_TIMESTAMP_MILLIS };
    const none = { milliseconds: -1000 };
    expect(module.asked.map((asked) => (asked as { now: unknown }).now)).toEqual(
        [
            [last, last, none],
            [last, last, none],
            [last, last, last],
            [first, first, none],
        ].flat(),
    );
});

test('a text with half a character is handed as one the module refuses by its name', async () => {
    const module = fake();
    expect(await useWasm(module)).toBe(true);
    const half = 'a\ud800';
    const signing = Signing.hmac('k1', KEY);
    for (const [kind, mint] of [
        ['bad_purpose', { purpose: half, lasts: 60 }],
        ['bad_subject', { purpose: 'invite', lasts: 60, subject: half }],
        ['bad_issuer', { purpose: 'invite', lasts: 60, issuer: half }],
        ['bad_audience', { purpose: 'invite', lasts: 60, audience: half }],
    ] as const) {
        await expect(signing.mint(NOW, mint)).rejects.toThrow(new TokenError(kind));
    }
    const keys = Keys.none().hmac('k1', KEY);
    for (const [kind, expected] of [
        ['bad_purpose', { purpose: half }],
        ['bad_issuer', { purpose: 'invite', issuer: half }],
        ['bad_audience', { purpose: 'invite', audience: half }],
    ] as const) {
        await expect(keys.read(NOW, '', expected)).rejects.toThrow(new TokenError(kind));
    }
    const codes = Codes.of(KEY);
    await expect(codes.mint(half, 'ada')).rejects.toThrow(new TokenError('bad_purpose'));
    await expect(codes.mint('sign-in', half)).rejects.toThrow(new TokenError('bad_subject'));
    // Rust reads no JSON that writes half a character.
    expect(JSON.stringify(module.asked)).not.toContain('ud800');
});

test('a code minted through the module is kept and holds as the own code keeps it', async () => {
    expect(await useWasm(fake())).toBe(true);
    const codes = Codes.of(KEY);
    const { code, kept } = await codes.mint('sign-in', 'ada');
    expect((await codes.kept('sign-in', 'ada', code.expose())).equals(kept)).toBe(true);
    expect(await codes.holds(kept, 'sign-in', 'ada', code.expose())).toBe(true);
    expect(await codes.holds(kept, 'sign-in', 'bob', code.expose())).toBe(false);
});

test("the module's refusals are read as the package's, and what is none of its kinds is not", async () => {
    const codes = Codes.of(KEY);
    const kept = await codes.kept('sign-in', 'ada', '123456');
    const hash = Hash.of('t');
    expect(await useWasm(throwing({ kind: 'expired', message: 'expired' }))).toBe(true);
    await expect(codes.kept('sign-in', 'ada', '123456')).rejects.toThrow(new TokenError('expired'));
    expect(() => Token.random()).toThrow(new TokenError('expired'));
    expect(() => Hash.of('t')).toThrow(new TokenError('expired'));
    expect(() => hash.holds('t')).toThrow(new TokenError('expired'));
    expect(await useWasm(throwing({ kind: 'request', message: 'no JSON' }))).toBe(true);
    await expect(codes.holds(kept, 'sign-in', 'ada', '123456')).rejects.toThrow(TypeError);
    const other = { kind: 'other', message: 'what' };
    expect(await useWasm(throwing(other))).toBe(true);
    await expect(codes.mint('sign-in', 'ada')).rejects.toBe(other);
});

test('a module that broke off mints and reads nothing more', async () => {
    const module = fake();
    await useWasm({
        ...module,
        tokenRandom: () => {
            throw Object.assign(new Error('unreachable'), { name: 'RuntimeError' });
        },
    });
    expect(() => Token.random()).toThrow(Fault);
    await expect(
        Signing.hmac('k1', KEY).mint(NOW, { purpose: 'invite', lasts: 60 }),
    ).rejects.toThrow(Fault);
    await expect(Codes.of(KEY).kept('sign-in', 'ada', '123456')).rejects.toThrow(Fault);
    expect(module.asked).toEqual([]);
    expect(whyNot()).toContain('the module broke off');
});
