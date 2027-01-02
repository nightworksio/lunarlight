// A module required: the package's own code never answers in its place. The requirement stays for as
// long as the package is loaded, so these run in a file of their own, in the order written.
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    Alike,
    Gate,
    Learned,
    ModuleRequired,
    Redactor,
    holdsKey,
    reference,
    requireWasm,
    spelled,
    spellings,
    useWasm,
} from '../src/index.ts';
import { fake } from './fake.ts';

/** Everything the package asks a module for. */
const ASKS: readonly (() => unknown)[] = [
    () => new Redactor(),
    () => new Gate([new Secret('hunter2')]),
    () => new Alike(),
    () => new Learned(8).redactor(),
    () => spelled('a', 'base64'),
    () => spellings(new Secret('a')),
    () => holdsKey({ named: ['pin'] }, 'PIN'),
    () => reference.isReference('SERVER_TOKEN'),
];

test('a module that is refused where one is required is thrown at, and so is every call', async () => {
    await expect(useWasm(fake('0.0.0-other'), { required: true })).rejects.toThrow(ModuleRequired);
    await expect(requireWasm(fake('0.0.0-other'))).rejects.toThrow(
        'the module is required for redact, and the module carries redact 0.0.0-other',
    );
    for (const ask of ASKS) {
        expect(ask).toThrow(ModuleRequired);
    }
});

test('a module that is taken answers every call, and what it cannot be handed is refused', async () => {
    expect(await useWasm(fake(), { required: true })).toBe(true);
    for (const ask of ASKS) {
        expect(ask).not.toThrow();
    }
    expect(new Redactor().text('token=a')).toBe('token=[REDACTED]');
    const half = 'a\ud800';
    const whole = new TypeError('a module that is required reads whole characters alone');
    expect(() => spelled(half, 'base64')).toThrow(whole);
    expect(() => spellings(new Secret(half))).toThrow(whole);
    const alike = new Alike();
    expect(alike.difference([1], [2])?.pointers).toEqual(['/0']);
    for (const [held, taken] of [
        [undefined, null],
        [[1], [undefined]],
    ]) {
        expect(() => alike.difference(held, taken)).toThrow(
            new TypeError('a module that is required reads JSON alone'),
        );
    }
});

test('the requirement stays where no module is given after', async () => {
    expect(await useWasm(undefined)).toBe(false);
    for (const ask of ASKS) {
        expect(ask).toThrow(ModuleRequired);
    }
});
