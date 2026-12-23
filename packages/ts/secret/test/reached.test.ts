// Whether a client reaches a name that holds an A-label, beyond what the vectors of
// `vectors/secret/bound/` hold: the names that come back as another or as none, and what the
// platform is asked.
import { expect, test, vi } from 'vitest';

import { Host, HostError } from '../src/index.ts';
import { reached } from '../src/reached.ts';
import { thrown } from '../../tools/thrown.ts';

test('a name is reached where UTS #46 gives it back as it is written', () => {
    for (const [name, is] of [
        ['api.example', true],
        ['a--b.example', true],
        ['xn--bcher-kva.example', true],
        ['a.xn--p1ai', true],
        ['xn--e1afmkfd.xn--p1ai', true],
        ['xn--fa-hia.de', true],
        ['axn--a.example', true],
        // It writes a character no name holds, nothing, ASCII alone, or no text at all.
        ['xn--a.example', false],
        ['xn--.example', false],
        ['xn--abc-.example', false],
        ['xn--bcher-kv.example', false],
        ['xn--mnchen-3ya.xn--a', false],
        ['xn--9.example', false],
        // A surrogate, which is no character.
        ['xn--ib9b.example', false],
        // A joiner alone, a capital, a text that is not normalised, a mark first, and a
        // character a name is written without.
        ['xn--1ug.example', false],
        ['xn--bcher-2pa.example', false],
        ['xn--ab-uub.example', false],
        ['xn--a-ubb.example', false],
        ['xn--ab-5da.example', false],
    ] as const) {
        expect(reached(name), name).toBe(is);
    }
});

test('the platform is asked for the text an A-label writes, and never for the label', () => {
    const asked = vi.spyOn(URL, 'canParse');
    try {
        expect(reached('xn--bcher-kva.xn--p1ai')).toBe(true);
        expect(reached('axn--a.xn--9')).toBe(false);
        expect(asked.mock.calls).toEqual([['https://bücher.рф'], ['https://axn--a.']]);
    } finally {
        asked.mockRestore();
    }
});

test('a host with an A-label no client reaches is refused whatever the platform reads', () => {
    for (const text of ['xn--a.example', 'XN--A.example.', 'api.xn--a']) {
        const refused = thrown(() => Host.read(text));
        expect(refused, text).toBeInstanceOf(HostError);
        expect([(refused as HostError).kind, (refused as HostError).at], text).toEqual([
            'unreached',
            0,
        ]);
    }
    expect(String(Host.read('XN--BCHER-KVA.example.'))).toBe('xn--bcher-kva.example');
});
