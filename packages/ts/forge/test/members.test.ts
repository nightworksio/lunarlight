// A member the Rust crate's types name is refused written twice, as serde refuses a field written
// twice, and every member they name is read as the type it names, the ones nothing is kept of too.
import { expect, test } from 'vitest';

import { Commit } from '../src/index.ts';
import { kindOf } from './thrown.ts';

test("the account GitHub matched a commit's author to is read whole, its kind too", () => {
    const commit = (author: string): string =>
        `{"sha":"s","commit":{"message":"m"},"author":${author}}`;
    expect(Commit.one('github', commit('{"login":"ana","type":"User"}')).login()).toBe('ana');
    expect(Commit.one('github', commit('null')).login()).toBeUndefined();
    for (const author of [
        '{"login":"ana","type":"User","type":"Bot"}',
        '{"login":"ana","type":5}',
        '{"type":"User"}',
    ]) {
        expect(kindOf(() => Commit.one('github', commit(author)))).toBe('malformed');
    }
});
