// What the package hands a module and how it reads the answers, with a module of its own making that
// answers with the package's own code: every vector drawn, keyed, judged and checked through it, and
// the module's refusals read as the package's.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { Fault } from '@nightworksio/lunarlight-handoff';
import { Secret } from '@nightworksio/lunarlight-secret';
import { afterEach, expect, test } from 'vitest';

import { counted, reaching } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import {
    CrossSite,
    Form,
    Limits,
    SessionError,
    SessionId,
    SessionKey,
    useWasm,
    whyNot,
} from '../src/index.ts';
import { VERSION } from '../src/wasm.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';
import { fake } from './fake.ts';

const EPOCH = new Date(0);

afterEach(async () => {
    await useWasm(undefined);
});

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted({ ...fake() });
    expect(await useWasm(count.module)).toBe(true);
    expect(whyNot()).toBeUndefined();
    const all = cases().filter((vector) => !vector.path.includes('bad-origin'));
    expect(all.length).toBeGreaterThan(50);
    expect(await failures(all, reaching(count, answer))).toEqual([]);
});

test('the version is the one of the package', () => {
    const manifest = JSON.parse(
        readFileSync(join(import.meta.dirname, '../package.json'), 'utf8'),
    ) as { version: string };
    expect(VERSION).toBe(manifest.version);
});

test('a module without any one of the functions the package asks of it is refused', async () => {
    for (const name of ['sessionDraw', 'sessionKey', 'sessionStanding', 'sessionCheck']) {
        expect(await useWasm({ ...fake(), [name]: undefined })).toBe(false);
        expect(whyNot()).toBe(
            `the module exports no ${name}: it is not started, or was built without session`,
        );
    }
});

test('the bytes an id is drawn from are wiped once the module drew it', async () => {
    const module = fake();
    expect(await useWasm(module)).toBe(true);
    let given = new Uint8Array();
    const id = SessionId.draw((into) => {
        into.fill(3);
        given = into;
    });
    expect(id.expose()).toBe('AwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwM');
    expect(module.asked).toEqual([32]);
    expect([...given]).toEqual(new Array<number>(32).fill(0));
});

test('an id the module names where it handed none is its fault, never an id', async () => {
    const json = JSON.stringify({ id: { secret: 1 }, key: 'x' });
    expect(await useWasm({ ...fake(), sessionDraw: () => ({ json, secrets: ['id'] }) })).toBe(true);
    expect(() => SessionId.draw((into) => into.fill(3))).toThrow(Fault);
});

test('a module of another version is refused, and the own code answers', async () => {
    expect(await useWasm(fake('0.0.0-other'))).toBe(false);
    expect(whyNot()).toContain('0.0.0-other');
    expect(SessionKey.of('id').toString()).toMatch(/^sha256:/u);
});

test('what the host could not draw is handed as too few bytes, and refused', async () => {
    const module = fake();
    expect(await useWasm(module)).toBe(true);
    const failing = () => {
        throw new Error('no random');
    };
    expect(() => SessionId.draw(failing)).toThrow(new SessionError('unrandom'));
    expect(SessionId.draw().key()).toBeInstanceOf(SessionKey);
    expect(module.asked).toEqual([0, 32, { presented: { secret: 0 } }]);
});

test('every part of a request is handed over, a form with its tokens and without one', async () => {
    const module = fake();
    const lent: string[][] = [];
    expect(
        await useWasm({
            ...module,
            sessionCheck: (request: string, secrets: string[]) => {
                lent.push([...secrets]);
                return module.sessionCheck(request, secrets);
            },
        }),
    ).toBe(true);
    const site = CrossSite.of(['https://notes.example']);
    const expected = new Secret('token');
    expect(site.check('POST', null, undefined, new Form(expected, 'token'))).toBe('unsaid');
    expect(() => site.check('POST', undefined, null, new Form(expected))).toThrow(
        new SessionError('form_token'),
    );
    expect(site.check('POST', ['same-origin'], 'https://elsewhere.example')).toBe('own');
    // What is handed beside a request is the form's tokens, each once, and nothing else.
    expect(lent).toEqual([['token', 'token'], ['token'], []]);
    expect(Limits.of().left(EPOCH, new Date(10_999))).toBe(86_390);
    expect(module.asked.at(-1)).toEqual({
        idle: 7200,
        absolute: 86_400,
        created: { milliseconds: 0 },
        seen: { milliseconds: 0 },
        now: { milliseconds: 10_999 },
    });
    expect(SessionKey.read(SessionKey.of('id').toString()).equals(SessionKey.of('id'))).toBe(true);
    expect(() => SessionKey.read('sha256:no')).toThrow(new SessionError('bad_key'));
});

test("what is none of the module's kinds is not read as the package's", async () => {
    const other = Object.assign(new Error('what'), { kind: 'other' });
    expect(
        await useWasm({
            ...fake(),
            sessionStanding: () => {
                throw other;
            },
        }),
    ).toBe(true);
    expect(() => Limits.of().standing(EPOCH, EPOCH, EPOCH)).toThrow(other);
});

test('a module that broke off draws and judges nothing more', async () => {
    const module = fake();
    await useWasm({
        ...module,
        sessionKey: () => {
            throw Object.assign(new Error('unreachable'), { name: 'RuntimeError' });
        },
    });
    expect(() => SessionKey.of('id')).toThrow(Fault);
    expect(() => SessionId.draw()).toThrow(Fault);
    expect(() => Limits.of().standing(EPOCH, EPOCH, EPOCH)).toThrow(Fault);
    expect(module.asked).toEqual([]);
    expect(whyNot()).toContain('the module broke off');
});
