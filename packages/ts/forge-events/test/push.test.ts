// What a push's commits name beside their people: the accounts the forge tied them to.
import { expect, test } from 'vitest';

import { root } from '../../forge/src/read.ts';
import { PushedCommit } from '../src/index.ts';

test("a push's commit names the accounts its author and its committer are tied to", () => {
    const read = (author: object, committer: object) =>
        PushedCommit.read(
            'github',
            root(JSON.stringify({ id: 'a', message: 'm', author, committer })),
        ).commit();
    const ana = { name: 'Ana', email: 'ana@example.com' };
    const tied = read({ ...ana, username: 'ana' }, { ...ana, username: 'ci[bot]' });
    expect([tied.login(), tied.committerAccount()?.login()]).toEqual(['ana', 'ci[bot]']);
    expect([tied.authorAccount()?.bot(), tied.committerAccount()?.bot()]).toEqual([false, true]);
    const untied = read(ana, ana);
    expect([untied.authorAccount(), untied.committerAccount()]).toEqual([undefined, undefined]);
});
