import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { fromHex } from '@nightworksio/lunarlight-encoding';

import { Limits, McpError, stdio } from '../src/index.ts';

const INVALID = '{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid Request"},"id":null}';
const PARSE = '{"jsonrpc":"2.0","error":{"code":-32700,"message":"Parse error"},"id":null}';

/** The bytes `hex` writes. */
function bytes(hex: string): Uint8Array {
    return fromHex(hex) ?? new Uint8Array();
}

/**
 * Every line of `chunks`, each bound to `most` bytes: the line, or the reason it is refused for.
 */
function read(most: number, chunks: readonly string[], finish = false): unknown[] {
    const lines = new stdio.Lines(new Limits().bytes(most));
    const all = chunks.flatMap((chunk) => lines.feed(bytes(chunk)));
    const last = finish ? lines.finish() : undefined;
    return [...all, ...(last === undefined ? [] : [last])].map((line) =>
        line instanceof McpError ? { error: line.kind } : line,
    );
}

test('lines are read however the bytes come', () => {
    expect(read(8, ['', '6162', '630a64650a0a66', '0a'])).toEqual(['abc', 'de', 'f']);
    expect(read(8, ['c3', 'a90a'])).toEqual(['é']);
    expect(read(8, ['0a0a0a'])).toEqual([]);
    expect(read(8, ['61620a6364'])).toEqual(['ab']);
    expect(read(8, ['61620a6364'], true)).toEqual(['ab', 'cd']);
    expect(read(4, ['61620a'], true)).toEqual(['ab']);
    expect(read(8, [], true)).toEqual([]);
    const lines = new stdio.Lines();
    const ping = '{"jsonrpc":"2.0","id":1,"method":"ping"}';
    expect(lines.feed(utf8(`${ping}\n`))).toEqual([ping]);
});

test('a carriage return before the end is no part of its line', () => {
    expect(read(8, ['670d0a0d0a680d6a0d0a', '6b0d', '0a'])).toEqual(['g', 'h\rj', 'k']);
    expect(read(8, ['670d'], true)).toEqual(['g']);
    expect(read(8, ['0d0d0a'])).toEqual(['\r']);
});

test('a line is held up to the bound and refused past it, once', () => {
    expect(
        read(4, ['616263640a', '6162', '6364', '0a6162636465', '666768', '696a0a6b6c0a']),
    ).toEqual(['abcd', 'abcd', { error: 'too_large' }, 'kl']);
    expect(read(4, ['616263', '64650a660a', '6162630d0a', '616263640d0a'])).toEqual([
        { error: 'too_large' },
        'f',
        'abc',
        { error: 'too_large' },
    ]);
    expect(read(4, ['6162636465'], true)).toEqual([{ error: 'too_large' }]);
    // What came before the refusal is dropped with it, and the next line begins anew.
    expect(read(4, ['6162', '636465', '0a', '66'], true)).toEqual([{ error: 'too_large' }, 'f']);
    expect(read(0, ['0a610a0a'])).toEqual([{ error: 'too_large' }]);
});

test('a line that is no UTF-8 is refused and the next is read', () => {
    expect(read(8, ['ff0a61620a'])).toEqual([{ error: 'not_utf8' }, 'ab']);
    expect(read(8, ['c3'], true)).toEqual([{ error: 'not_utf8' }]);
});

test('what is held is counted, and a reader holds a copy of it', () => {
    const lines = new stdio.Lines(new Limits().bytes(4));
    expect([lines.held(), JSON.stringify(lines)]).toEqual([0, '{"held":0,"skipping":false}']);
    const chunk = bytes('6162');
    lines.feed(chunk);
    chunk.fill(0x7a);
    expect(lines.held()).toBe(2);
    lines.feed(bytes('63'));
    expect([lines.held(), JSON.stringify(lines)]).toEqual([3, '{"held":3,"skipping":false}']);
    expect(inspect(lines)).toBe('Lines { held: 3, skipping: false }');
    expect(lines.feed(bytes('6465'))).toHaveLength(1);
    expect([lines.held(), JSON.stringify(lines)]).toEqual([0, '{"held":0,"skipping":true}']);
    lines.feed(bytes('66'));
    expect(lines.held()).toBe(0);
    expect(lines.finish()).toBeUndefined();
    expect(JSON.stringify(lines)).toBe('{"held":0,"skipping":false}');
    const kept = bytes('6162');
    lines.feed(kept);
    kept.fill(0x7a);
    expect(lines.finish()).toBe('ab');
    expect(lines.held()).toBe(0);
    expect(lines.finish()).toBeUndefined();
    expect(inspect(new stdio.Lines().feed(bytes('68756e746572320a')))).toBe("[ 'hunter2' ]");
});

test('a message is written as one line', () => {
    expect(stdio.line('{}')).toBe('{}\n');
    expect(stdio.line('')).toBe('\n');
    for (const message of ['a\nb', '{}\n', 'a\rb', '\r']) {
        expect(() => stdio.line(message)).toThrow(new McpError('embedded_newline'));
    }
});

test('a line that was refused is answered as no request, or as no JSON', () => {
    expect(stdio.refused(new McpError('too_large'))).toBe(INVALID);
    expect(stdio.refused(new McpError('not_utf8'))).toBe(PARSE);
});
