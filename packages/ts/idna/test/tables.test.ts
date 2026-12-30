// The tables as the crate reads them, held to the crate's own files: each line, the runs of a
// set, and what a line that is none of them comes to. The constants beside them are held to those
// the crate writes, with the bounds and the words of a host's name, which `bytes` has.
import {
    type HostNameFault,
    hostNameSays,
    MOST_HOST_BYTES,
    MOST_HOST_LABEL_BYTES,
} from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { source, tables } from '../../tools/files.ts';
import { IDNA, UTS46 } from '../src/data.ts';
import { ACE, UNICODE } from '../src/index.ts';
import { Runs, Tables } from '../src/table.ts';

test("the constants, and the words of each fault of a host's name, are the crate's", () => {
    const faults: readonly HostNameFault[] = [
        'empty',
        'too_long',
        'empty_label',
        'label_too_long',
        'character',
        'hyphen',
        'numeric',
    ];
    expect(tables('idna')).toEqual({
        ACE,
        HOST: {
            FAULTS: faults.map((fault) => [fault, hostNameSays(fault)]),
            MOST_BYTES: MOST_HOST_BYTES,
            MOST_LABEL_BYTES: MOST_HOST_LABEL_BYTES,
        },
        UNICODE,
    });
});

test("the tables are the crate's, at its version of Unicode", () => {
    expect(IDNA).toBe(source('crates/lunarlight-unicode/data/idna.txt'));
    const kept = source('crates/lunarlight-unicode/data/uts46.txt')
        .split('\n')
        .filter((line) => !line.startsWith('mapped '));
    expect(UTS46).toBe(kept.join('\n'));
    expect(kept).toHaveLength(5);
    expect(IDNA.startsWith(`idna unicode ${UNICODE}\n`)).toBe(true);
    expect(UTS46.startsWith(`uts46 unicode ${UNICODE}\n`)).toBe(true);
});

test('the tables are read as the crate reads them', () => {
    const read = Tables.get();
    expect(Tables.get()).toBe(read);
    expect(read.pvalid.has(0x61) && read.pvalid.has(0xe9)).toBe(true);
    expect(read.pvalid.has(0x41) || read.pvalid.has(0xb7)).toBe(false);
    expect(read.marks.has(0x301)).toBe(true);
    expect(read.bidis).toHaveLength(13);
    expect(read.joinings).toHaveLength(4);
    expect(read.scripts).toHaveLength(5);
    expect(
        [0x61, 0x5d0, 0x628, 0x660, 0x31, 0x2d, 0x200c, 0x300, 0xb7].map((code) => read.bidi(code)),
    ).toEqual(['L', 'R', 'AL', 'AN', 'EN', 'ES', 'BN', 'NSM', 'ON']);
    expect([0x628, 0x627, 0xa872, 0x64b, 0x61].map((code) => read.joining(code))).toEqual([
        'D',
        'R',
        'L',
        'T',
        'U',
    ]);
    // THIN YEH, which Unicode 14 added, and PEPET, a mark Unicode 16 added and ArabicShaping.txt
    // leaves to its general category.
    expect([0x886, 0x897].map((code) => read.joining(code))).toEqual(['D', 'T']);
    expect(read.script(0x3b1, 'Greek') && !read.script(0x61, 'Greek')).toBe(true);
    expect([0x94d, 0x301, 0x61].map((code) => read.class(code))).toEqual([9, 230, 0]);
    expect(read.composite(0x61, 0x301)).toBe(0xe1);
    expect(read.parts(0xe1)).toEqual([0x61, 0x301]);
    const runs = Runs.read(['x', '10-y', '20', '30-31', '']);
    expect(runs.runs()).toEqual([
        [0x20, 0x20],
        [0x30, 0x31],
    ]);
    expect([0x31, 0x32, 0x1f, 0x20].map((code) => runs.has(code))).toEqual([
        true,
        false,
        false,
        true,
    ]);
    const odd = Tables.read(
        'bidi XX 1\njoining Q 1\nccc x 1\ncompose 61+300 x=1=2 61+301=e1\nother 1',
    );
    expect(odd.bidis.map(([class_]) => class_)).toEqual(['other']);
    expect(odd.joinings.length + odd.classes.length).toBe(0);
    expect(odd.compositions()).toBe(1);
});

test('a class the Bidi rule takes in no label is none of its own, and a deviation is read by its run', () => {
    const read = Tables.get();
    expect([0x20, 0x9, 0xa].map((code) => read.bidi(code))).toEqual(['other', 'other', 'other']);
    expect([0x61, 0xe9, 0x5d0, 0x200d].map((code) => read.valid.has(code))).toEqual([
        true,
        true,
        true,
        false,
    ]);
    expect([0x41, 0xad, 0x80, 0xdf].map((code) => read.valid.has(code))).toEqual([
        false,
        false,
        false,
        false,
    ]);
    expect(read.deviations.runs()).toEqual([
        [0xdf, 0xdf],
        [0x3c2, 0x3c2],
        [0x200c, 0x200d],
    ]);
    expect(Tables.read('deviation =1 2=3').deviations.runs()).toEqual([[2, 2]]);
});

test('a run of the tables is one code point or two, in hexadecimal and nothing else', () => {
    expect(Runs.read(['1-2', '5', '1-2-3', 'zz1', '1zz', '-']).runs()).toEqual([
        [1, 2],
        [5, 5],
    ]);
    expect(Runs.none().runs()).toEqual([]);
    const read = Tables.read('ccc 1x 41\nccc x1 42\ncompose 61+301=e1x x61+301=e1\nscript');
    expect(read.classes).toEqual([]);
    expect(read.compositions()).toBe(0);
    expect(read.scripts.map(([name]) => name)).toEqual(['']);
    expect(Tables.get().script(0x5d0, 'Greek')).toBe(false);
    expect(Tables.get().script(0x5d0, 'Hebrew')).toBe(true);
});
