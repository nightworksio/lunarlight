// A module that is required of `useWasm` and refused. The requirement stays for as long as the
// package is loaded, so this runs in a file of its own.
import { expect, test } from 'vitest';

import { ModuleRequired, useWasm } from '../src/index.ts';

test('a module that is refused where one is required of it is thrown at', async () => {
    await expect(useWasm({ versions: () => '{}' }, { required: true })).rejects.toThrow(
        ModuleRequired,
    );
});
