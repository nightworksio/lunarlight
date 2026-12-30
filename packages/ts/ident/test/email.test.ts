import { expect, test } from 'vitest';

import { ATEXT, HIDDEN, beyondAscii, dotAtom, hides } from '../src/index.ts';

test('a dot-atom is runs of atext joined by single dots', () => {
    for (const text of ['a', 'a.b', 'first.last', ATEXT, '0.9', 'a.b.c']) {
        expect(dotAtom(text, 'ascii'), text).toBe(true);
        expect(dotAtom(text, 'utf8'), text).toBe(true);
    }
    for (const text of ['', '.', '.a', 'a.', 'a..b', 'a b', 'a@b', 'a"b', 'a(b', 'a,b', 'a\\b']) {
        expect(dotAtom(text, 'ascii'), text).toBe(false);
        expect(dotAtom(text, 'utf8'), text).toBe(false);
    }
});

test('a character beyond ASCII is taken only where asked and seen', () => {
    expect(dotAtom('josé', 'ascii')).toBe(false);
    expect(dotAtom('josé.名前', 'utf8')).toBe(true);
    expect(dotAtom('a😀b', 'utf8')).toBe(true);
    for (const unseen of ['\u0085', '\u00a0', '\u3000', '\u202e', '\u200b', '\ufeff']) {
        expect(beyondAscii(unseen), unseen).toBe(false);
        expect(dotAtom(`a${unseen}b`, 'utf8'), unseen).toBe(false);
    }
    expect(beyondAscii('a')).toBe(false);
    expect(beyondAscii('\u007f')).toBe(false);
    expect(beyondAscii('é')).toBe(true);
});

test('what hides is each range whole and nothing beside it', () => {
    for (const [first, last] of HIDDEN) {
        expect(hides(String.fromCodePoint(first))).toBe(true);
        expect(hides(String.fromCodePoint(last))).toBe(true);
        expect(hides(String.fromCodePoint(first - 1))).toBe(false);
        expect(hides(String.fromCodePoint(last + 1))).toBe(false);
    }
    expect(hides('a') || hides('é')).toBe(false);
});
