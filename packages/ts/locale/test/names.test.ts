import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import { RTL, line } from '../src/cldr.ts';
import { NAMES } from '../src/data.ts';
import { Tag, isIso6391 } from '../src/index.ts';

test('the names are the ones every implementation reads', () => {
    expect(NAMES).toBe(source('crates/lunarlight-locale/data/names.txt'));
    expect(line(NAMES, 'cldr')).toBe('49');
    expect(line(NAMES, 'keys').split(' ')).toHaveLength(668);
    expect(RTL).toContain('Hebr');
    expect(RTL).not.toContain('Latn');
});

test('a language is named, and a name names its language once it is folded', () => {
    const tag = Tag.parse('nl-BE');
    expect([tag.englishName(), tag.ownName()]).toEqual(['Flemish', 'Vlaams']);
    expect(Tag.named('VLAAMS')?.text).toBe('nl-BE');
    // Asked again, from what was kept.
    expect(Tag.named('vlaams')?.text).toBe('nl-BE');
    expect(Tag.named('Volapük')?.text).toBe('vo');
    expect(Tag.parse('x-ours').englishName()).toBeUndefined();
    expect(Tag.parse('tl').ownName()).toBeUndefined();
    // Half a character is in no name.
    expect(Tag.named('Dutch\uD800')).toBeUndefined();
    expect(Tag.named('')).toBeUndefined();
});

test('a language is written as its script is', () => {
    expect(Tag.parse('und-IL').direction()).toBe('rtl');
    expect(Tag.parse('qaa-Arab').direction()).toBe('rtl');
    expect(Tag.parse('qaa').direction()).toBe('ltr');
    expect(Tag.parse('en').direction()).toBe('ltr');
});

test('a code of ISO 639-1 is one of its 183 in any case, and its capitals are ASCII', () => {
    expect(isIso6391('NL')).toBe(true);
    expect(isIso6391('iw')).toBe(false);
    // The Kelvin sign is no `k`.
    expect(isIso6391('Kn')).toBe(false);
    expect(isIso6391('kn')).toBe(true);
});
