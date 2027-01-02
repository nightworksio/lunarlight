// A module that does not match the package is refused, and the package's own code answers every
// vector without calling into it.
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { built, counted, passing, versioned, without } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { useWasm, whyNot } from '../src/index.ts';
import { answer, places } from './answer.ts';

const module = await built('openid');

test('a module that does not match is refused, and every vector is answered without it', async () => {
    for (const refused of [
        versioned(module, '0.0.0-other'),
        without(module, 'openidCheck'),
        without(module, 'openidScreen'),
    ]) {
        const count = counted(refused);
        expect(await useWasm(count.module)).toBe(false);
        expect(whyNot()).toBeDefined();
        expect(await failures(vectorsOf('openid'), passing(count, answer), places)).toEqual([]);
    }
    // A build without openid carries no check, and is refused too.
    expect(await useWasm(await built('redact'))).toBe(false);
    expect(whyNot()).toBe(
        'the module exports no openidCheck: it is not started, or was built without openid',
    );
    expect(await useWasm(module)).toBe(true);
    expect(whyNot()).toBeUndefined();
});
