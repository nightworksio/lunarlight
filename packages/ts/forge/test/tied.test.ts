// The account a commit is tied to: whoever its node names, however little it says of them.
import { expect, test } from 'vitest';

import { Commit } from '../src/index.ts';

/** The account a commit is tied to whose author is `author`, or the kind it is refused with. */
function tied(author: unknown): string | undefined {
    const commit = { sha: 'a'.repeat(40), author, commit: { message: 'Fix' }, parents: [] };
    try {
        return Commit.one('github', JSON.stringify(commit)).authorAccount()?.login();
    } catch (error) {
        return String((error as { kind?: unknown }).kind);
    }
}

test('a commit is tied to an account that is named by its login alone', () => {
    expect(tied({ login: 'ana' })).toBe('ana');
    expect(tied({ login: 'ana', id: 7, type: 'User' })).toBe('ana');
});

test('a commit is tied to nobody where no part of an account is there, and is refused where one is', () => {
    expect([tied({}), tied(null)]).toEqual([undefined, undefined]);
    expect([tied({ id: 7 }), tied({ type: 'User' })]).toEqual(['malformed', 'malformed']);
});
