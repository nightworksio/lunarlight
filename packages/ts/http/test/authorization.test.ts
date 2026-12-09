import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Authorization } from '../src/index.ts';

test('a parameter is found in any case, and nothing is shown', () => {
    const read = Authorization.parse('Digest username="ana", response="s3cr3t"');
    expect(read?.parameter('RESPONSE')?.expose()).toBe('s3cr3t');
    expect(read?.parameter('nonce')).toBeUndefined();
    expect(read?.token68()).toBeUndefined();
    expect(read?.is('DIGEST')).toBe(true);
    expect(JSON.stringify(read)).not.toContain('s3cr3t');
    expect(inspect(read, { customInspect: false, showHidden: true })).not.toContain('s3cr3t');
    expect(Authorization.parse(`Bearer ${'a'.repeat(Authorization.MOST_BYTES)}`)).toBeUndefined();
    expect(Authorization.parse('Bearer abc')?.basic()).toBeUndefined();
});
