import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { uniqueTree, uniqueValue } from '../src/unique.ts';

test('a key named twice is refused, and anything else is read as serde_json reads it', () => {
    const tree = (text: string) => uniqueTree(utf8(text));
    expect(tree('{"a":1,"b":[{"c":2}]}')).toEqual([{ a: 1, b: [{ c: 2 }] }]);
    expect(tree('{"aud":"a","aud":"b"}')).toBe('repeated');
    expect(tree('[{"x":1},{"y":{"z":1,"z":2}}]')).toBe('repeated');
    expect(tree('{"a":1,"\\u0061":2}')).toBe('repeated');
    expect(tree('[{"a":1},{"a":2}]')).toEqual([[{ a: 1 }, { a: 2 }]]);
    expect(tree('{')).toBeUndefined();
    expect(tree('')).toBeUndefined();
    expect(uniqueTree(new Uint8Array([0xff]))).toBeUndefined();
    expect(tree(`${'['.repeat(200)}${']'.repeat(200)}`)).toBeUndefined();
    expect(uniqueValue(utf8('{"a":1}'))).toEqual({ a: 1 });
    expect(uniqueValue(utf8('{"a":1,"a":1}'))).toBeUndefined();
    expect(uniqueValue(utf8('{'))).toBeUndefined();
});
