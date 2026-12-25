// The words of address, each rule of finding them held on its own, as the Rust crate holds it: the
// vectors hold the two implementations to each other, and these hold this one to its reasons.
import { expect, test, vi } from 'vitest';

import { runsOf, source, tables } from '../../tools/files.ts';
import { isWord, lower } from '../src/address.ts';
import { line } from '../src/cldr.ts';
import { ADDRESS } from '../src/data.ts';
import { type Address, type AddressWord, AddressWords, Tag } from '../src/index.ts';
import { SMALL_LETTERS, WORD } from '../src/unicode.ts';

/** What a mark is told apart by: its word, its way, whether it is ambiguous, and its bytes. */
type Found = [string, Address, boolean, number, number];

/** The words of a language that has them. */
function words(language: string): AddressWords {
    const known = Tag.parse(language).addressing();
    if (!(known instanceof AddressWords)) {
        throw new TypeError(`${language} is ${known}`);
    }
    return known;
}

function told(known: AddressWords, text: string): Found[] {
    return known
        .marks(text)
        .map(({ word, address, ambiguous, start, end }) => [
            word.word,
            address,
            ambiguous,
            start,
            end,
        ]);
}

function found(language: string, text: string): Found[] {
    return told(words(language), text);
}

/** The texts of the words of one way. */
function texts(known: AddressWords, address: Address): string[] {
    return known.words.filter((word) => word.address === address).map((word) => word.word);
}

/** A word of a language that is not there, to hold one rule at a time. */
function made(word: string, address: Address, marks = ''): AddressWord {
    return {
        word,
        address,
        exact: marks.includes('x'),
        ambiguous: marks.includes('a'),
        ambiguousAtStart: marks.includes('s'),
    };
}

test('the words are the ones every implementation reads, and say they are written by hand', () => {
    expect(ADDRESS).toBe(source('crates/lunarlight-locale/data/address.txt'));
    expect(line(ADDRESS, 'ends')).toBe('.!?…:');
    expect(line(ADDRESS, 'one-way')).toBe('en');
    // Made from nothing but the generator's own tables, as the first thing the file says.
    expect(ADDRESS.split('\n')[0]).toBe('address hand-written');
});

test("each table of characters is the Unicode crate's file, of its one version", () => {
    const version = String(tables('unicode')['UNICODE']);
    expect(WORD).toBe(source('crates/lunarlight-unicode/data/word.txt'));
    expect(SMALL_LETTERS).toBe(source('crates/lunarlight-unicode/data/small-letters.txt'));
    expect(WORD.split('\n')[0]).toBe(`word unicode ${version}`);
    expect(SMALL_LETTERS.split('\n')[0]).toBe(`small-letters unicode ${version}`);
});

test('a language has words, one way or nothing known', () => {
    // Whatever its script, and under a name that is replaced.
    for (const oneWay of ['en', 'en-GB', 'en-Cyrl', 'en-GB-oed']) {
        expect([oneWay, Tag.parse(oneWay).addressing()]).toEqual([oneWay, 'one_way']);
    }
    for (const unknown of [
        'sv',
        'ja',
        'he',
        'iw',
        'und',
        'und-DE',
        'x-ours',
        'i-klingon',
        'zxx',
        'qaa-Latn',
    ]) {
        expect([unknown, Tag.parse(unknown).addressing()]).toEqual([unknown, 'unknown']);
    }
    for (const listed of ['cs', 'de', 'es', 'fr', 'it', 'nl', 'pl', 'pt', 'ro', 'ru', 'uk']) {
        expect(texts(words(listed), 'formal'), listed).not.toEqual([]);
        expect(texts(words(listed), 'informal'), listed).not.toEqual([]);
    }
});

test("the words are the canonical language's, whatever else the tag says", () => {
    const german = words('de').words;
    for (const same of ['DE', 'de-AT', 'de-Latn', 'de-Latn-CH', 'de-1996', 'de-u-co-phonebk']) {
        expect(words(same).words, same).toEqual(german);
    }
    expect(words('mo').words).toEqual(words('ro').words);
    expect(texts(words('nl'), 'formal')).toEqual(['u', 'uw', 'uwe', 'uzelf']);
    expect(texts(words('it'), 'informal')).toEqual(['tu', 'te', 'ti', 'tuo', 'tua', 'tuoi', 'tue']);
    // The formal words come first, whichever line a word is of.
    expect(words('nl').words.map((word) => word.address)).toEqual([
        ...Array.from({ length: 4 }, () => 'formal'),
        ...Array.from({ length: 7 }, () => 'informal'),
    ]);
});

test("a tag in another script than its language's is unknown", () => {
    expect(Tag.parse('de-Cyrl').addressing()).toBe('unknown');
    expect(Tag.parse('ru-Latn').addressing()).toBe('unknown');
    expect(Tag.parse('uk-Latn-UA').addressing()).toBe('unknown');
    expect(words('ru-Cyrl').words).toEqual(words('ru').words);
    expect(words('uk-Cyrl-UA').words).toEqual(words('uk').words);
});

test("a region adds its words to its language's", () => {
    const formal = texts(words('pt'), 'formal');
    expect(formal).not.toContain('você');
    expect(words('pt-BR').words).toEqual(words('pt').words);
    expect(texts(words('pt-PT'), 'formal')).toEqual([...formal, 'você']);
    expect(texts(words('pt-PT'), 'informal')).toEqual(texts(words('pt'), 'informal'));

    const river = [...texts(words('es'), 'informal'), 'vos'];
    for (const plate of ['es-AR', 'es-PY', 'es-UY', 'es-Latn-AR']) {
        expect(texts(words(plate), 'informal'), plate).toEqual(river);
        expect(texts(words(plate), 'formal'), plate).toEqual(texts(words('es'), 'formal'));
    }
    expect(words('es-MX').words).toEqual(words('es').words);
});

test('a word is read with its marks', () => {
    const [sie] = words('de').words;
    expect(sie).toEqual(made('Sie', 'formal', 'xs'));
    const [vous] = words('fr').words;
    expect(vous).toEqual(made('vous', 'formal', 'a'));
    const ru = words('ru').words;
    expect(ru.find((word) => word.word === 'вы')).toEqual(made('вы', 'formal', 'xa'));
    expect(words('de').words.find((word) => word.word === 'du')).toEqual(made('du', 'informal'));
    expect(words('fr').words.find((word) => word.word === "t'")).toEqual(made("t'", 'informal'));
});

test('a word is found whole, with its way and its place', () => {
    expect(found('de', 'Haben Sie Ihr Konto, hast du deins?')).toEqual([
        ['Sie', 'formal', false, 6, 9],
        ['Ihr', 'formal', false, 10, 13],
        ['du', 'informal', false, 26, 28],
    ]);
    // At the end of the text, and as the whole of it.
    expect(found('de', 'du')).toEqual([['du', 'informal', false, 0, 2]]);
    expect(found('de', '')).toEqual([]);
    expect(found('de', ' .,;-')).toEqual([]);
    // A text that ends within a word has none of it.
    expect(found('de', 'd')).toEqual([]);
    expect(found('de', 'und dei')).toEqual([]);
    // Not at the start, in the middle or at the end of a longer word.
    for (const longer of ['durch', 'Kakadu', 'Dual', 'Industrie', 'du_', 'du2', '2du', '_du']) {
        expect(found('de', longer), longer).toEqual([]);
    }
    expect(found('nl', 'een uur')).toEqual([]);
    expect(found('nl', 'zou')).toEqual([]);
    expect(found('it', 'tutto')).toEqual([]);
});

test('an apostrophe and a hyphen are of no word', () => {
    expect(found('de', "Hast du's? Kannst-du")).toEqual([
        ['du', 'informal', false, 5, 7],
        ['du', 'informal', false, 18, 20],
    ]);
    expect(found('fr', 'Voulez-vous')).toEqual([['vous', 'formal', true, 7, 11]]);
    // French `t'` is found with its apostrophe, straight or curled, and a `t` without one is not:
    // the `t` of `a-t-il` addresses nobody.
    expect(found('fr', "Je t'aime, t’as vu, a-t-il")).toEqual([
        ["t'", 'informal', false, 3, 5],
        ['t’', 'informal', false, 11, 15],
    ]);
    expect(found('fr', 't')).toEqual([]);
    expect(found('fr', "et'")).toEqual([]);
});

test('a word is found in any case unless it is exact', () => {
    for (const written of ['du', 'Du', 'DU', 'dU']) {
        expect(found('de', `und ${written}`), written).toEqual([['du', 'informal', false, 4, 6]]);
    }
    // Past ASCII, by the capitals the data holds.
    expect(found('ro', 'ȚIE')).toEqual([['ție', 'informal', false, 0, 4]]);
    expect(found('ru', 'и ТЕБЯ, и Твоё')).toEqual([
        ['тебя', 'informal', false, 3, 11],
        ['твоё', 'informal', false, 16, 24],
    ]);
    // An exact word is found as it is written and no other way.
    for (const other of ['und sie', 'und SIE', 'und sIE', 'und ihnen', 'und IHNEN']) {
        expect(found('de', other), other).toEqual([]);
    }
    expect(found('it', 'per LA, per LEI')).toEqual([]);
    expect(found('it', 'per La, per Lei')).toEqual([
        ['La', 'formal', true, 4, 6],
        ['Lei', 'formal', false, 12, 15],
    ]);
    // The same letters in small ones are another word of the language.
    expect(found('de', 'wenn ihr und Ihr')).toEqual([
        ['ihr', 'informal', true, 5, 8],
        ['Ihr', 'formal', false, 13, 16],
    ]);
    expect(found('ru', 'для вас и для Вас, ВАС')).toEqual([
        ['вас', 'formal', true, 7, 13],
        ['Вас', 'formal', false, 24, 30],
    ]);
});

test('a capital tells nothing where a sentence starts', () => {
    const sie = (text: string) => found('de', text).map(([, , ambiguous]) => ambiguous);
    for (const starts of [
        'Sie',
        ' Sie',
        '„Sie',
        '(Sie',
        'Gut. Sie',
        'Gut! Sie',
        'Gut? Sie',
        'Gut… Sie',
        'Gut: Sie',
        'Gut.\u00A0»Sie',
        'Gut\nSie',
        'Gut\n\n- Sie',
        '1. Sie',
        'z.B. Sie',
    ]) {
        expect(sie(starts), starts).toEqual([true]);
    }
    for (const within of [
        'Haben Sie',
        'Gut, Sie',
        'Gut; Sie',
        'Gut - Sie',
        'Gut (Sie',
        'Gut „Sie',
        'Gut\tSie',
        'Gut\rSie',
        'Gut. Haben Sie',
        'a Sie',
        '1 Sie',
    ]) {
        expect(sie(within), within).toEqual([false]);
    }
    expect(sie('Sie haben. Sie! Haben Sie Ihr')).toEqual([true, true, false, false]);
    // A word in any case is as sure where a sentence starts as within one.
    expect(found('de', 'Du')).toEqual([['du', 'informal', false, 0, 2]]);
});

test('only a word marked so is ambiguous, and only one marked so where a sentence starts', () => {
    const known = new AddressWords([
        made('Ab', 'formal', 'x'),
        made('Cd', 'formal', 'xs'),
        made('ef', 'formal', 'a'),
        made('gh', 'informal'),
    ]);
    expect(told(known, 'Ab Cd ef gh. Ab Cd ef gh')).toEqual([
        ['Ab', 'formal', false, 0, 2],
        ['Cd', 'formal', false, 3, 5],
        ['ef', 'formal', true, 6, 8],
        ['gh', 'informal', false, 9, 11],
        ['Ab', 'formal', false, 13, 15],
        ['Cd', 'formal', false, 16, 18],
        ['ef', 'formal', true, 19, 21],
        ['gh', 'informal', false, 22, 24],
    ]);
    expect(told(known, 'Cd')).toEqual([['Cd', 'formal', true, 0, 2]]);
    // Nothing is of a language without words, and a word of no characters is found nowhere.
    expect(told(new AddressWords([]), 'Ab Cd ef gh')).toEqual([]);
    expect(told(new AddressWords([made('', 'formal')]), 'Ab Cd ef gh')).toEqual([]);
});

test('a text is not normalized, and a mark is of its word', () => {
    expect(found('es', 'tú')).toEqual([['tú', 'informal', false, 0, 3]]);
    expect(found('es', 'tu')).toEqual([['tu', 'informal', false, 0, 2]]);
    // Decomposed, it is neither `tú` nor `tu`, and `té` is no `te`.
    expect(found('es', 'tu\u0301')).toEqual([]);
    expect(found('es', 'te\u0301')).toEqual([]);
    expect(found('es', 'té')).toEqual([]);
    expect(found('ru', 'твое\u0308')).toEqual([]);
    // A soft hyphen keeps a word whole, and a zero width space parts two.
    expect(found('de', 'du\u00ADrch')).toEqual([]);
    expect(found('de', 'du\u200Brch')).toEqual([['du', 'informal', false, 0, 2]]);
});

test('a mark is where its bytes say, and where the string has it', () => {
    // Two bytes and one unit, three and one, four and two, and half a pair: three and one.
    const text = 'é € 😀 \uD800 Ihnen, dir; 😀Dein';
    const marks = words('de').marks(text);
    expect(marks.map(({ start, end, index, length }) => [start, end, index, length])).toEqual([
        [16, 21, 9, 5],
        [23, 26, 16, 3],
        [32, 36, 23, 4],
    ]);
    const bytes = new TextEncoder().encode(text);
    for (const { start, end, index, length } of marks) {
        const there = new TextDecoder().decode(bytes.subarray(start, end));
        expect(text.slice(index, index + length)).toBe(there);
    }
    expect(marks.map((mark) => [mark.word.word, mark.address])).toEqual([
        ['Ihnen', 'formal'],
        ['dir', 'informal'],
        ['dein', 'informal'],
    ]);
    // A word's own characters are counted as the text writes them.
    const [tie] = words('ro').marks('€ ȚIE');
    expect([tie?.start, tie?.end, tie?.index, tie?.length]).toEqual([4, 8, 2, 3]);
    // Half a pair is of no word, so it parts two, and a letter past U+FFFF is of one.
    expect(found('de', 'du\uDC00rch')).toEqual([['du', 'informal', false, 0, 2]]);
    expect(found('de', 'du𝐚')).toEqual([]);
    expect(found('de', '𝐚du')).toEqual([]);
});

test('the marks are in order and apart', () => {
    const text = 'Вы и ты, «вам» — Твоё… Ваше: тебя!\nВас';
    const marks = words('ru').marks(text);
    expect(marks.map((mark) => mark.ambiguous)).toEqual([
        true,
        false,
        true,
        false,
        true,
        false,
        true,
    ]);
    let before = 0;
    for (const { start, end } of marks) {
        expect(before).toBeLessThanOrEqual(start);
        expect(start).toBeLessThan(end);
        before = end;
    }
    // As many marks as words, each found once.
    expect(words('de').marks('du '.repeat(10_000))).toHaveLength(10_000);
});

test('a character is of a word as the table says, at each end of every run', () => {
    const held = runsOf(WORD);
    expect(held).toHaveLength(840);
    for (const [first, last] of held) {
        const edges = [first - 1, first, last, last + 1].map((point) =>
            isWord(String.fromCodePoint(point)),
        );
        expect(edges, first.toString(16)).toEqual([false, true, true, false]);
        expect(isWord(String.fromCodePoint(Math.floor((first + last) / 2)))).toBe(true);
    }
    expect(held[0]).toEqual([0x30, 0x39]);
    expect(held.at(-1)).toEqual([0xe0100, 0xe01ef]);
    for (const ofWord of [
        'a',
        'Z',
        '0',
        '9',
        '_',
        'é',
        'я',
        '\u0301',
        '\u00AD',
        '²',
        '\u{E01EF}',
        // Only the first character of a text is asked.
        'a-',
        'é ',
        '\u{1D41A}.',
    ]) {
        expect(isWord(ofWord), ofWord).toBe(true);
    }
    for (const ofNone of [
        // No character, past the end of a text, is of no word.
        '',
        '\0',
        ' ',
        '\n',
        "'",
        '’',
        '-',
        '.',
        '/',
        ':',
        '@',
        '[',
        '`',
        '{',
        '«',
        '\u00A0',
        '\u200B',
        '—',
        '\uD800',
        '\uDFFF',
        '\u{E01F0}',
        '\u{10FFFF}',
        '-a',
        ' é',
        '.\u{1D41A}',
        '\uD800a',
    ]) {
        expect(isWord(ofNone), ofNone).toBe(false);
    }
});

test('a capital has its small letter, and nothing else has one', () => {
    const cases: readonly (readonly [string, string])[] = [
        ['A', 'a'],
        ['B', 'b'],
        ['D', 'd'],
        ['Z', 'z'],
        ['À', 'à'],
        ['Þ', 'þ'],
        ['Ā', 'ā'],
        ['Ё', 'ё'],
        ['Я', 'я'],
        ['Σ', 'σ'],
        ['Ț', 'ț'],
        ['\u01C4', '\u01C6'],
        ['\u01C5', '\u01C6'],
        ['\u1E9E', 'ß'],
        ['\u212A', 'k'],
        ['\u{1E900}', '\u{1E922}'],
        ['\u{1E921}', '\u{1E943}'],
    ];
    for (const [capital, small] of cases) {
        expect(lower(capital), capital).toBe(small);
    }
    for (const none of [
        'd',
        'z',
        ' ',
        '=',
        '',
        '@',
        '[',
        '×',
        'ß',
        'é',
        'İ',
        'AB',
        '😀',
        '\uD800',
        '\uFFFD',
        '\u{1E922}',
    ]) {
        expect(lower(none), none).toBeUndefined();
    }
});

test('every capital of the table has the small letter written for it', async () => {
    // The letters are made once, by whoever asks first, so a module of its own makes them here.
    vi.resetModules();
    const own = await import('../src/address.ts');
    // Each word of the table: a run of capitals, or one alone, and the small letter of the first.
    const written = [...SMALL_LETTERS.matchAll(/ ([0-9a-f]+)(?:-([0-9a-f]+))?=([0-9a-f]+)/gu)];
    expect(written).toHaveLength(677);
    let capitals = 0;
    for (const [, start = '', end = start, small = ''] of written) {
        const [first, last] = [Number.parseInt(start, 16), Number.parseInt(end, 16)];
        expect(last, start).toBeGreaterThanOrEqual(first);
        for (let capital = first; capital <= last; capital += 1) {
            const letter = Number.parseInt(small, 16) + capital - first;
            expect(own.lower(String.fromCodePoint(capital)), capital.toString(16)).toBe(
                String.fromCodePoint(letter),
            );
            capitals += 1;
        }
    }
    expect(capitals).toBe(1487);
});

test('no text is found as two words of a language', () => {
    const keys = new Set(
        ADDRESS.split('\n').flatMap((written) => /^(?:in)?formal-(\S+) /.exec(written)?.[1] ?? []),
    );
    expect(keys.size).toBe(15);
    for (const key of keys) {
        const known = words(key);
        expect(known.words.length, key).toBeLessThan(100);
        for (const { word } of known.words) {
            const marks = known.marks(word);
            expect(
                marks.map((mark) => [mark.word.word, mark.start, mark.index]),
                `${key} ${word}`,
            ).toEqual([[word, 0, 0]]);
            expect(marks[0]?.length).toBe(word.length);
        }
    }
});
