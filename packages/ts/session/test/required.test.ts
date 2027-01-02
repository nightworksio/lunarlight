// A module required: the package's own code never answers in its place. The requirement stays for as
// long as the package is loaded, so these run in a file of their own, in the order written.
import { expect, test } from 'vitest';

import {
    CrossSite,
    Limits,
    ModuleRequired,
    SessionError,
    SessionId,
    SessionKey,
    requireWasm,
    useWasm,
} from '../src/index.ts';
import { fake } from './fake.ts';

const EPOCH = new Date(0);

test('a module that is refused where one is required is thrown at, and so is every call', async () => {
    await expect(useWasm(fake('0.0.0-other'), { required: true })).rejects.toThrow(ModuleRequired);
    await expect(requireWasm(fake('0.0.0-other'))).rejects.toThrow(ModuleRequired);
    expect(() => SessionId.draw()).toThrow('the module is required for session');
    expect(() => SessionKey.of('id')).toThrow(ModuleRequired);
    expect(() => Limits.of().standing(EPOCH, EPOCH, EPOCH)).toThrow(ModuleRequired);
    expect(() => CrossSite.of(['https://notes.example']).check('POST', null, null)).toThrow(
        ModuleRequired,
    );
});

test('a module that is taken answers every call', async () => {
    const module = fake();
    expect(await useWasm(module, { required: true })).toBe(true);
    expect(Limits.of().standing(EPOCH, EPOCH, new Date(10_000))).toBe('live');
    expect(module.asked).toHaveLength(1);
});

test('the requirement stays where no module is given after', async () => {
    expect(await useWasm(undefined)).toBe(false);
    const thrown = (() => {
        try {
            return SessionId.draw();
        } catch (error) {
            return error;
        }
    })();
    expect(thrown).toBeInstanceOf(ModuleRequired);
    expect(thrown).not.toBeInstanceOf(SessionError);
});
