import { expect, test } from 'vitest';

import { siteOf } from '../src/fields.ts';
import { hereEnd, hereIn, lastHere, propertiesAt, withheldOf } from '../src/opener.ts';
import { utf8 } from './texts.ts';

test('a tag and an anchor stand before a value', () => {
    for (const [text, ends, words, at] of [
        ['!a b', true, ['a'], 3],
        ['&a\t b', true, ['a'], 4],
        ['!a &b c', true, ['a', 'b'], 6],
        ['&a !b c', true, ['a', 'b'], 6],
        ['!a !b c', true, ['a'], 3],
        ['&a &b c', true, ['a'], 3],
        ['!!str &b c', true, ['b'], 9],
        ['!!strs b', true, ['!strs'], 7],
        ['!<tag:a> b', true, [], 9],
        ['!<!a> b', true, [], 6],
        ['!<a> b', true, ['<a>'], 5],
        ['! b', true, [], 2],
        // Alone, or before a comment, one is a value, unless it is known.
        ['!a', true, [], 0],
        ['&a', true, [], 0],
        ['!a # b', true, [], 0],
        ['!!str', true, [], 5],
        ['!!str # b', true, [], 6],
        // A marker follows.
        ['!a ', false, ['a'], 3],
        ['!a', false, ['a'], 2],
        ['a !b', true, [], 0],
        // No tag ends in what ends a word between brackets, or a statement.
        ['!a, b', true, [], 0],
        ['&a; b', true, [], 0],
        ['!a) b', true, [], 0],
        ['!a] b', true, [], 0],
        ['!a &b} c', true, ['a'], 3],
        // One that ends as a key does is one of the two, but where it is a key.
        ['&a: b', true, ['a:'], 4],
        ['!a= b', true, ['a='], 4],
        ['!a &key: b', true, ['a'], 3],
        ['', true, [], 0],
    ] as const) {
        const isKeyed = (end: number) => text.slice(0, end).endsWith('key:');
        const read = propertiesAt(utf8(text), 0, { ends }, isKeyed);
        const found = read.words.map(([start, end]) => text.slice(start, end));
        expect([found, read.at], text).toEqual([words, at]);
        expect(read.stop, text).toBe(text.includes('key:') ? text.indexOf('key:') + 4 : undefined);
    }
});

test('a here-document is known by what begins it', () => {
    for (const [text, form, here] of [
        ['<<EOT', 'joined', ['EOT', 'exact', true]],
        ['<< end_KEY x', 'spaced', ['end_KEY', 'exact', true]],
        ['<<\\EOT;', 'joined', ['EOT', 'exact', true]],
        ["<<'EOT' x", 'flag', ['EOT', 'exact', true]],
        ['<<-EOT', 'joined', ['EOT', 'tabs', true]],
        ['<<-EOT', 'flag', ['EOT', 'tabs', true]],
        ['<<-EOT', 'spaced', ['EOT', 'blanks', true]],
        ['<<-EOT', 'yaml', ['EOT', 'blanks', true]],
        ['<<~EOT', 'joined', ['EOT', 'blanks', true]],
        ['$(cat <<-EOT', 'spaced', ['EOT', 'tabs', true]],
        ['"$( cat <<EOT', 'joined', ['EOT', 'exact', true]],
        // A word that is none by custom may be a secret.
        ['<<hunter2', 'joined', ['hunter2', 'exact', false]],
        ['<<EOT1', 'joined', ['EOT1', 'exact', false]],
        ['<<EOT_', 'joined', ['EOT_', 'exact', false]],
        ['<<"two words" x', 'joined', ['two words', 'exact', false]],
        ["<<'EOT", 'joined', ['EOT', 'exact', false]],
        // PHP is written after a blank, and where a word by custom ends a line.
        ['<<<EOT \t', 'spaced', ['EOT', 'php', true]],
        ["<<<'EOT'", 'yaml', ['EOT', 'php', true]],
        ['<<<EOT', 'joined', ['EOT', 'php', true]],
        ['<<<EOT x', 'spaced', ['EOT', 'php', false]],
        ['<<<hunter2', 'spaced', ['hunter2', 'php', false]],
        ['<<<EOT x', 'joined', ['EOT', undefined, false]],
        ['<<<hunter2', 'joined', ['hunter2', undefined, false]],
        ['<<< "a b" c', 'flag', ['a b', undefined, false]],
        ['<<<EOT', 'flag', ['EOT', undefined, false]],
        ['$(cat <<<EOT)', 'spaced', ['EOT)', undefined, false]],
        // A here-string between quotes is a part of what they are around.
        ['"$(cat <<<EOT)"', 'joined', undefined],
        ['<<', 'joined', undefined],
        ['<EOT', 'joined', undefined],
        ['<<<<EOT', 'joined', undefined],
        ['a <<EOT', 'joined', undefined],
        ['$ <<EOT', 'joined', undefined],
        ['$(cat EOT', 'joined', undefined],
    ] as const) {
        const line = utf8(text);
        const found = hereIn(line, 0, siteOf(form, true, lastHere(line)));
        const said = found && [text.slice(...found.word), found.ends, found.isUsual];
        expect(said, text).toEqual(here);
    }
});

test('what a marker follows is left to it', () => {
    for (const [text, here] of [
        ['<<EOT', ['EOT', false]],
        ['<<EOT ', ['EOT', true]],
        ['<<', ['', false]],
        ['<<<"', ['', false]],
        ['$(', ['', false]],
        ['$', undefined],
    ] as const) {
        const line = utf8(text);
        const found = hereIn(line, 0, siteOf('joined', false, lastHere(line)));
        expect(found && [text.slice(...found.word), found.isUsual], text).toEqual(here);
    }
});

test('the last here-document of a line is found before a string', () => {
    for (const [line, last] of [
        ['<<a <<b', 4],
        ['<<a <<<b', 0],
        ['<<<a <<<b', 5],
        ['<a <<<<b <', -1],
        ['', -1],
    ] as const) {
        expect(lastHere(utf8(line)), line).toBe(last);
    }
});

test('the command a here-document is given to goes, where it is more than a name', () => {
    for (const [text, withheld] of [
        ['$(cat <<EOT', []],
        ['$(a b <<EOT', ['a b']],
        ['$(a b <<hunter2', ['a b', 'hunter2']],
        ['$(a1 <<<b', ['a1', 'b']],
        ['<<$TOKEN', ['$TOKEN']],
        ['<<<$TOKEN', []],
    ] as const) {
        const line = utf8(text);
        const here = hereIn(line, 0, siteOf('joined', true, lastHere(line)));
        const parts = here && withheldOf(line, here).map(([start, end]) => text.slice(start, end));
        expect(parts, text).toEqual(withheld);
    }
});

test('a here-document ends at its word', () => {
    for (const [line, ending, end] of [
        ['EOT', 'exact', 3],
        ['\tEOT', 'exact', undefined],
        ['EOT ', 'exact', undefined],
        ['EOT;', 'exact', undefined],
        ['\t\tEOT', 'tabs', 5],
        ['\t EOT', 'tabs', undefined],
        ['\tEOT;', 'tabs', undefined],
        ['\t EOT', 'blanks', 5],
        [' EOT;', 'blanks', undefined],
        [' \tEOT;', 'php', 5],
        ['EOT, 1', 'php', 3],
        ['EOT', 'php', 3],
        ['EOTX', 'php', undefined],
        ['EOT_', 'php', undefined],
        ['EO', 'exact', undefined],
    ] as const) {
        expect(hereEnd(utf8(line), utf8('EOT'), ending), `${line} ${ending}`).toBe(end);
    }
});
