// A name of ASCII as UTS #46 reads it, beyond what the vectors of `vectors/secret/bound/read/`
// hold through `secret`: each check of a label an A-label writes, alone.
import { expect, test } from 'vitest';

import { points, punycode } from '@nightworksio/lunarlight-shared';

import { failures } from '../../tools/vectors.ts';
import { keptAsAscii } from '../src/index.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

/** The name whose first label writes `text` in Punycode. */
function named(text: string): string {
    return `xn--${String(punycode(points(text)))}.example`;
}

test('the cases that run inside workerd are answered here', async () => {
    expect(await failures(cases(), answer)).toEqual([]);
});

test('a name with no A-label is kept, and one whose A-labels write labels UTS #46 takes', () => {
    for (const name of [
        'api.example',
        'a--b.example',
        'axn--a.example',
        'localhost',
        'xn--bcher-kva.example',
        'xn--e1afmkfd.xn--p1ai',
        named('\u03c2'),
        named('\u00df'),
        named('\uac00'),
    ]) {
        expect(keptAsAscii(name), name).toBe(true);
    }
});

test('an A-label that writes no label UTS #46 takes is not kept, by each of its checks', () => {
    for (const name of [
        // No Punycode, nothing, ASCII alone, and Punycode written otherwise than it is encoded.
        'xn--9.example',
        'xn--.example',
        'xn--abc-.example',
        'xn---tda.example',
        'api.xn--a',
        // Not in NFC, a label that itself starts with `xn--`, and a mark first.
        named('a\u0308b'),
        named('\u1100\u1161'),
        named('xn--\u00e9'),
        named('\u0301a'),
        // A capital, a character the mapping takes out, and one nothing may hold.
        named('B\u00fccher'),
        named('a\u00adb'),
        named('\u0080'),
        // A joiner where its rule does not take it.
        named('\u200d'),
        named('a\u200cb'),
        named('a\u200db'),
    ]) {
        expect(keptAsAscii(name), name).toBe(false);
    }
    // The label after `xn--` is read whole: one more character of it is another label.
    expect(keptAsAscii(named('xn-\u00e9'))).toBe(true);
});

test('a joiner is kept after a virama, and a non-joiner between two that join', () => {
    expect(keptAsAscii(named('\u0915\u094d\u200d'))).toBe(true);
    expect(keptAsAscii(named('\u0915\u094d\u200c'))).toBe(true);
    expect(keptAsAscii(named('\u0628\u200c\u0628'))).toBe(true);
    expect(keptAsAscii(named('\u0628\u200d\u0628'))).toBe(false);
});

test('a name with a label written right to left holds every label to the Bidi rule', () => {
    expect(keptAsAscii('xn--4dbc.example')).toBe(true);
    expect(keptAsAscii('a1.xn--kgbechtv')).toBe(true);
    expect(keptAsAscii('1a.xn--kgbechtv')).toBe(false);
    expect(keptAsAscii('1a.example')).toBe(true);
    expect(keptAsAscii(named('a\u05d0'))).toBe(false);
    expect(keptAsAscii(named('\u05d0a'))).toBe(false);
});

test('a name with an A-label of any length is read, past what one call takes as arguments', () => {
    // 200 000 characters are more than about 124 000, which V8 takes as one call's arguments.
    expect(keptAsAscii(`xn--${'a'.repeat(200_000)}-.example`)).toBe(false);
});
