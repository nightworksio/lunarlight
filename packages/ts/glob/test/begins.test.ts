import { expect, test } from 'vitest';

import { Glob, Options } from '../src/index.ts';
import { textsOf } from '../../tools/texts.ts';
import { quick } from '../../tools/quick.ts';

const CLASSES = new Options().classes(true);

test('a beginning could match exactly where some short path that begins so matches', () => {
    const ends = textsOf(['a', 'b', '/'], quick(4, 3));
    const beginnings = textsOf(['a', 'b', '/'], 2);
    for (const options of [
        new Options(),
        new Options().deep(false),
        new Options().segments(false),
    ]) {
        for (const written of textsOf(['a', '*', '?', '/'], quick(4, 3))) {
            const glob = Glob.with(written, options);
            for (const beginning of beginnings) {
                expect(glob.couldMatch(beginning), `${written} ${beginning}`).toBe(
                    ends.some((end) => glob.matches(beginning + end)),
                );
            }
        }
    }
});

test('a class that takes nothing is passed by no path', () => {
    const glob = Glob.with('a*[z-a]b*', CLASSES);
    expect(glob.couldMatch('')).toBe(false);
    expect(glob.couldMatch('ab')).toBe(false);
    expect(Glob.with('a[b-c]', CLASSES).couldMatch('a')).toBe(true);
    // A class that takes a `/` alone takes nothing over paths.
    const slash = 'a[!\0-.0-\u{10ffff}]';
    expect(Glob.with(slash, CLASSES).couldMatch('a')).toBe(false);
    expect(Glob.with(slash, CLASSES.segments(false)).couldMatch('a')).toBe(true);
});

test('a half of a character is read as U+FFFD', () => {
    expect(Glob.new('\ufffd*').couldMatch('\ud800')).toBe(true);
});
