// Every vector of `vectors/secret/`, whose shapes are written at the head of
// `crates/lunarlight-secret/tests/vectors.rs`. A case's kind is told by its first directory.
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { type Fields, failures, fields, kinded, list, text } from '../../tools/vectors.ts';
import { excerpt, isSecret } from '../src/index.ts';
import { expired, redactionOf } from './expired.ts';
import { answered } from './lines.ts';
import { takenOut } from './taken.ts';

/** What this package answers for `input`, by the kind its case's first directory names. */
function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'setting': {
            const { name } = fields(rest, ['name']);
            return { secret: isSecret(text(name)) };
        }
        case 'withheld': {
            const { lines } = fields(rest, ['lines']);
            return list(lines).map((line) => answered(text(line)));
        }
        case 'excerpt': {
            const { said, most } = fields(rest, ['said', 'most']);
            return excerpt(text(said), Number(most));
        }
        case 'without-secrets':
            return takenOut(fields(rest, ['text', 'secrets', 'named']));
        case 'redaction':
            return redactionOf(fields(rest, ['redaction']));
        case 'expired':
            return expired(fields(rest, ['expires', 'at']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

test('every vector is answered', async () => {
    const all = kinded(vectorsOf('secret'));
    expect(all.length).toBeGreaterThan(20);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'setting', name: 'a', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
});
