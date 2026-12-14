// What the vectors do not ask: that the bound is the Rust crate's, and the shape of an answer.
import { expect, test } from 'vitest';

import { MOST_TITLE_BYTES, readBump } from '../src/index.ts';

test('a bump is its package and its two versions, the first undefined where unsaid', () => {
    expect(readBump('Bump serde from v1.0.1 to 1.0.2')).toEqual({
        package: 'serde',
        from: '1.0.1',
        to: '1.0.2',
    });
    expect(readBump('Update dependency left-pad to v2.0.1')).toEqual({
        package: 'left-pad',
        from: undefined,
        to: '2.0.1',
    });
});

test('a title is held to its bytes in UTF-8, not to its characters', () => {
    const title = 'Bump é from 1 to 2 in ';
    const fill = (bytes: number): string => `${title}${'x'.repeat(bytes)}`;
    // `é` is two bytes in UTF-8 and one unit of a string.
    const fits = MOST_TITLE_BYTES - title.length - 1;
    expect(readBump(fill(fits))?.package).toBe('é');
    expect(readBump(fill(fits + 1))).toBeUndefined();
});

test('a keyword in another script is no keyword', () => {
    expect(readBump('Bump Kelvin from 1 to 2')?.package).toBe('Kelvin');
    expect(readBump('BUMP x FROM 1 TO 2')?.package).toBe('x');
    expect(readBump('Bumр x from 1 to 2')).toBeUndefined();
});

test('an arrow opens a title with its presentation selector or without', () => {
    expect(readBump('⬆️ Bump a from 1 to 2')?.package).toBe('a');
    expect(readBump('⬆ Bump a from 1 to 2')?.package).toBe('a');
});

test('a title is read as its words between single spaces, whatever white space parts them', () => {
    expect(readBump(' \tBump a\ffrom 1  to 2\n')).toEqual({ package: 'a', from: '1', to: '2' });
});

test('a pinned title says no version it goes from, and its requirement is no exception', () => {
    expect(readBump('Pin a to 2')?.to).toBe('2');
    expect(readBump('Pin a requirement to ~> 2 from 1')).toBeUndefined();
});

test('the tags, the type, the gitmoji and the arrow are taken off in any order', () => {
    expect(readBump('[Bump a from 1 to 2')).toBeUndefined();
    expect(readBump('[] Bump a from 1 to 2')?.package).toBe('a');
    expect(readBump('Bump :a: from 1 to 2')?.package).toBe(':a:');
    expect(readBump(':arrow_up: Bump a from 1 to 2')?.package).toBe('a');
    expect(readBump('⬆Bump a from 1 to 2')?.package).toBe('a');
    expect(readBump('⬆️Bump a from 1 to 2')?.package).toBe('a');
    expect(readBump('⬆️ [deps] Bump a from 1 to 2')?.package).toBe('a');
    expect(readBump('chore: Bump a from 1 to 2')?.package).toBe('a');
    expect(readBump('chore(deps)!: Bump a from 1 to 2')?.package).toBe('a');
});

test("a version ends at the first of a bot's suffixes", () => {
    expect(readBump('Bump a from 1 to 2 in /x (y)')?.to).toBe('2');
    expect(readBump('Bump a from 1 to 2 (y) in /x')?.to).toBe('2');
});
