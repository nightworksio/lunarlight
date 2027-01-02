// A name a person typed as UTS #46 reads it, as the crate's `to_ascii` and `to_unicode` read it:
// mapped, normalised, each label checked by the options asked, and written in ASCII or Unicode.
// The hosts of `vectors/url/wpt/host/` read each through `url` as well.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';
import {
    IdnaError,
    KINDS,
    type Kind,
    MOST_LABEL_CHARACTERS,
    OPTIONS,
    STRICT,
    says,
    toAscii,
    toUnicode,
} from '../src/index.ts';

/** Why `domain` is refused by the options, or `undefined` where it is not. */
function refused(domain: string, options = OPTIONS): Kind | undefined {
    try {
        toAscii(domain, options);
        return undefined;
    } catch (error) {
        expect(error).toBeInstanceOf(IdnaError);
        return (error as IdnaError).kind;
    }
}

test('a name is mapped, normalised and written in ASCII', () => {
    expect(toAscii('example.com')).toBe('example.com');
    expect(toAscii('EXAMPLE.com')).toBe('example.com');
    expect(toAscii('B\u00fccher.example')).toBe('xn--bcher-kva.example');
    expect(toAscii('Bu\u0308cher.example')).toBe('xn--bcher-kva.example');
    // Fullwidth letters and an ideographic full stop are mapped; a soft hyphen is dropped.
    expect(toAscii('\uff27\uff4f\u3002com')).toBe('go.com');
    expect(toAscii('ex\u00adample')).toBe('example');
    // Jamo are put together into the syllable they write, and a syllable is kept whole.
    expect(toAscii('\u1100\u1161')).toBe('xn--o39a');
    expect(toAscii('\uac00')).toBe('xn--o39a');
    expect(toAscii('')).toBe('');
    expect(toAscii('a..b.')).toBe('a..b.');
    // A character past the Basic Multilingual Plane is one character, not two halves.
    expect(toUnicode('\u{1d400}')).toBe('a');
});

test('an A-label is read and written again', () => {
    expect(toAscii('xn--bcher-kva.example')).toBe('xn--bcher-kva.example');
    expect(toAscii('XN--BCHER-KVA.example')).toBe('xn--bcher-kva.example');
    expect(toUnicode('xn--bcher-kva.example')).toBe('b\u00fccher.example');
    expect(toUnicode('EXAMPLE.com')).toBe('example.com');
    for (const name of ['xn--', 'xn--abc-', 'xn--ab\u00fc', 'xn--zz-', 'xn--99999999999']) {
        expect(refused(name), name).toBe('punycode');
    }
    // What an A-label writes is checked as any label is: `xn--a` writes U+0080, a control.
    expect(refused('xn--a')).toBe('disallowed');
    expect(refused('xn--1ug.example')).toBe('joiner');
    expect(refused('xn--xn--a-fsa')).toBe('hyphen');
    expect(refused('xn--a-wbb')).toBe('mark');
    // A label that only starts like one is no A-label.
    expect(toAscii('xn-a.xna--b.x')).toBe('xn-a.xna--b.x');
});

test('ß and final sigma are kept unless processing is transitional', () => {
    const transitional = { ...OPTIONS, transitionalProcessing: true };
    expect(toAscii('fa\u00df.de')).toBe('xn--fa-hia.de');
    expect(toAscii('fa\u00df.de', transitional)).toBe('fass.de');
    expect(toAscii('a\u200cb', transitional)).toBe('ab');
    // An A-label is read as it was registered, whatever the processing.
    expect(toAscii('xn--fa-hia.de', transitional)).toBe('xn--fa-hia.de');
});

test('each rule a label breaks is named', () => {
    expect(refused('a\ufffd')).toBe('disallowed');
    expect(refused('\u0301a')).toBe('mark');
    expect(refused('xn--a-ccb.example')).toBe('normalization');
    expect(refused('a\u200db')).toBe('joiner');
    expect(refused('\u05d0.1a')).toBe('bidi');
    expect(refused('a.xn--4db.1a')).toBe('bidi');
    // An empty label is passed over by the Bidi rule, which a name ending in its root's dot has.
    expect(toAscii('\u05d0.')).toBe('xn--4db.');
    // A decoded label is held to the characters a label may hold.
    expect(refused('xn--a-yoc')).toBe('bidi');
    expect(refused('xn--zn7c.com')).toBe('disallowed');
    expect(refused('\u00e9'.repeat(MOST_LABEL_CHARACTERS + 1))).toBe('too_long');
    expect(refused('\u00e9'.repeat(MOST_LABEL_CHARACTERS))).toBeUndefined();
    expect(['too_long', 'punycode']).toContain(refused(`xn--${'a'.repeat(MOST_LABEL_CHARACTERS)}`));
});

test('each option turns its check on and off', () => {
    expect(OPTIONS).toEqual({
        checkHyphens: false,
        checkBidi: true,
        checkJoiners: true,
        useStd3AsciiRules: false,
        transitionalProcessing: false,
        verifyDnsLength: false,
    });
    expect(STRICT).toEqual({
        ...OPTIONS,
        checkHyphens: true,
        useStd3AsciiRules: true,
        verifyDnsLength: true,
    });
    expect(toAscii('-a-')).toBe('-a-');
    expect(refused('-a', STRICT)).toBe('hyphen');
    expect(refused('a-', STRICT)).toBe('hyphen');
    expect(refused('ab--c', STRICT)).toBe('hyphen');
    expect(toAscii('ab-cd', STRICT)).toBe('ab-cd');
    expect(toAscii('abc-d', STRICT)).toBe('abc-d');
    expect(toAscii('a-b--', OPTIONS)).toBe('a-b--');
    expect(toAscii('a_b')).toBe('a_b');
    expect(refused('a_b', STRICT)).toBe('std3');
    expect(toAscii('az09-\u00e9', STRICT)).toBe('xn--az09--fsa');
    expect(['`', '{', '/', ':', ' '].map((ascii) => refused(`a${ascii}`, STRICT))).toEqual([
        'std3',
        'std3',
        'std3',
        'std3',
        'std3',
    ]);
    expect(toAscii('a\u200db', { ...OPTIONS, checkJoiners: false })).toBe('xn--ab-m1t');
    expect(toAscii('\u05d0.1a', { ...OPTIONS, checkBidi: false })).toBe('xn--4db.1a');
    expect(refused('a'.repeat(64), STRICT)).toBe('length');
    expect(toAscii('a'.repeat(64))).toBe('a'.repeat(64));
    expect(refused('a..b', STRICT)).toBe('length');
    expect(refused('', STRICT)).toBe('length');
    expect(refused('.', STRICT)).toBe('length');
    expect(refused('example.com.', STRICT)).toBe('length');
    expect(toAscii('example.com.')).toBe('example.com.');
    expect(toAscii('a', STRICT)).toBe('a');
    const name = ['a'.repeat(63), 'b'.repeat(63), 'c'.repeat(63), 'd'.repeat(61)].join('.');
    expect(toAscii(name, STRICT)).toBe(name);
    expect(refused(`${name}.`, STRICT)).toBe('length');
    expect(refused(`${name}e`, STRICT)).toBe('length');
});

test('every refusal has a kind, an id and a sentence of its own', () => {
    expect(KINDS).toEqual([
        'disallowed',
        'punycode',
        'hyphen',
        'mark',
        'normalization',
        'joiner',
        'bidi',
        'std3',
        'length',
        'too_long',
    ]);
    const sentences = new Set<string>();
    for (const kind of KINDS) {
        const error = new IdnaError(kind);
        expect([error.name, error.kind, error.said.id]).toEqual([
            'IdnaError',
            kind,
            `idna.name.${kind}`,
        ]);
        expect(error.message).toBe(says(kind));
        sentences.add(error.message);
    }
    expect(sentences.size).toBe(KINDS.length);
    expect(says('bidi')).toBe('a label of a name written right to left breaks the Bidi rule');
    expect(messages.nameStd3().english).toBe('a label holds ASCII that STD3 does not take');
    expect(JSON.stringify(messages.nameHyphen().said)).toBe(
        JSON.stringify({ id: 'idna.name.hyphen', arguments: {} }),
    );
});
