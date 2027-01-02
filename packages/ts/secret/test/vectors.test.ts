// Every vector of `vectors/secret/`, whose shapes are written at the head of
// `crates/lunarlight-secret/tests/vectors.rs`. A case's kind is told by its first directory, and
// by its first two below `bound/`.
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { type Fields, failures, fields, kinded, list, text } from '../../tools/vectors.ts';
import { excerpt, isSecret, pathWithoutCredentials } from '../src/index.ts';
import { boundRead, boundSent, places } from './bound.ts';
import { expired, matched, redactionOf } from './expired.ts';
import { answered, strictly } from './lines.ts';
import { takenOut } from './taken.ts';
import { drawn, repeated, shownOf, wholeOf } from './whole.ts';

/** What this package answers for `input`, by the kind its case's first directories name. */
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
        case 'strict': {
            const { strict } = fields(rest, ['strict']);
            return list(strict).map((line) => strictly(text(line)));
        }
        case 'excerpt': {
            const { said, most } = fields(rest, ['said', 'most']);
            return excerpt(text(said), Number(most));
        }
        case 'without-secrets':
            return takenOut(fields(rest, ['text', 'secrets', 'named']));
        case 'whole':
            return wholeOf(fields(rest, ['pieces', 'derived']));
        case 'address':
            return shownOf(fields(rest, ['address']));
        case 'drawn':
            return drawn(fields(rest, ['texts']));
        case 'repeated':
            return repeated(fields(rest, ['repeated', 'front', 'bytes']));
        case 'path':
            return pathWithoutCredentials(text(fields(rest, ['path'])['path']));
        case 'redaction':
            return redactionOf(fields(rest, ['redaction']));
        case 'expired':
            return expired(fields(rest, ['expires', 'at']));
        case 'same':
            return matched(fields(rest, ['held', 'presented']));
        case 'bound/read':
            return boundRead(fields(rest, ['hosts']));
        case 'bound/sent':
            return boundSent(fields(rest, ['bound', 'name', 'value', 'derived', 'host', 'secure']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

test('every vector is answered', async () => {
    const all = kinded(vectorsOf('secret'), (path) => (path.startsWith('bound/') ? 2 : 1));
    expect(all.length).toBeGreaterThan(80);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'setting', name: 'a', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'bound' })).toThrow('no kind of case bound');
    expect(() => answer({ kind: 'bound/read', hosts: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
