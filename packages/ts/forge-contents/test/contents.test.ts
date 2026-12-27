// What each forge writes of a repository's contents past what the vectors show: what a repository
// read whole leaves out or names that is none of those known, and a file's bytes shown and run.
import { inspect } from 'node:util';

import { Api, Cursor, type HttpResponse, type Repository } from '@nightworksio/lunarlight-forge';
import { expect, test } from 'vitest';

import { kindOf } from '../../forge/test/thrown.ts';
import { type Details, details, groupIssues, raw } from '../src/index.ts';

/** `repository` read whole from `body`, as its forge answers it. */
function read(repository: Repository, body: object): Details | undefined {
    const reading = details(repository);
    reading.start();
    const step = reading.answer({ status: 200, headers: [], body: JSON.stringify(body) });
    return step.act === 'done' ? step.found : undefined;
}

/** What GitHub writes of every repository, with `more`. */
function hub(more: object): object {
    return { id: 1, name: 'app', full_name: 'acme/app', html_url: 'https://x', ...more };
}

/** What GitLab writes of every project, with `more`. */
function lab(more: object): object {
    const named = { id: 9, path: 'app', path_with_namespace: 'acme/app', web_url: 'https://x' };
    return { ...named, ...more };
}

test('a project shows its own name, and any other repository the last of its path', () => {
    const gitlab = Api.gitlab().repository('acme/app');
    expect(read(gitlab, lab({ name: 'My App' }))?.title()).toBe('My App');
    expect(read(gitlab, lab({ name: 'My App' }))?.name()).toBe('app');
    expect(read(gitlab, lab({}))?.title()).toBe('app');
    expect(read(Api.github().repository('acme/app'), hub({}))?.title()).toBe('app');
});

test('custom properties are ordered by their names, a shorter before one it starts', () => {
    const found = read(
        Api.github().repository('acme/app'),
        hub({
            custom_properties: { '😀': 'f', ab: 'x', '｡': 'h', a: ['y', 'z'], é: 'e', z: 'w' },
        }),
    );
    // A character past U+FFFF comes after U+FF61 by its bytes, and before it by UTF-16's units.
    expect(found?.properties()).toEqual([
        ['a', ['y', 'z']],
        ['ab', ['x']],
        ['z', ['w']],
        ['é', ['e']],
        ['｡', ['h']],
        ['😀', ['f']],
    ]);
});

test('a custom property of neither a text nor a list of them is malformed', () => {
    const asked = Api.github().repository('acme/app');
    expect(kindOf(() => read(asked, hub({ custom_properties: { a: 1 } })))).toBe('malformed');
});

test('GitHub names who holds it and how it is seen, and flags it where it names nothing', () => {
    const asked = Api.github().repository('acme/app');
    const user = read(asked, hub({ owner: { type: 'User' }, private: false, template: true }));
    expect([user?.ownerKind(), user?.visibility(), user?.template()]).toEqual([
        'user',
        'public',
        true,
    ]);
    const bot = read(asked, hub({ owner: { type: 'Bot' } }));
    expect([bot?.ownerKind(), bot?.visibility(), bot?.properties(), bot?.topics()]).toEqual([
        undefined,
        'private',
        [],
        [],
    ]);
    expect(read(asked, hub({ owner: {} }))?.ownerKind()).toBeUndefined();
});

test('Forgejo says no kind of owner, and flags who may see it', () => {
    const asked = Api.codeberg().repository('acme/app');
    const found = read(
        asked,
        hub({
            owner: { type: 'Organization' },
            visibility: 'public',
            private: false,
            internal: true,
            allow_merge_commits: true,
            allow_rebase: false,
            allow_fast_forward_only_merge: true,
        }),
    );
    const merge = found?.merge();
    expect([found?.ownerKind(), found?.visibility()]).toEqual([undefined, 'internal']);
    expect([merge?.merge(), merge?.rebase(), merge?.fastForward(), merge?.squashOption()]).toEqual([
        true,
        false,
        true,
        undefined,
    ]);
});

test('GitLab says nothing of a merge method or a squash option it does not name', () => {
    const asked = Api.gitlab().repository('acme/app');
    const found = read(
        asked,
        lab({ merge_method: 'other', squash_option: 'sometimes', namespace: { kind: 'robot' } }),
    );
    const merge = found?.merge();
    expect([merge?.merge(), merge?.rebase(), merge?.fastForward(), merge?.squash()]).toEqual([
        undefined,
        undefined,
        undefined,
        undefined,
    ]);
    expect([found?.ownerKind(), found?.visibility(), found?.mergeTrains()]).toEqual([
        undefined,
        'private',
        undefined,
    ]);
    const plain = read(asked, lab({ namespace: {}, merge_trains_enabled: false }));
    expect([plain?.ownerKind(), plain?.mergeTrains()?.enabled()]).toEqual([undefined, false]);
    expect(
        read(asked, lab({ squash_option: 'never' }))
            ?.merge()
            .squash(),
    ).toBe(false);
});

test('GitLab names each merge method it knows, and a train its owner may override is enforced', () => {
    const asked = Api.gitlab().repository('acme/app');
    const methods = ['merge', 'rebase_merge', 'ff'].map((method) => {
        const merge = read(asked, lab({ merge_method: method }))?.merge();
        return [merge?.merge(), merge?.rebase(), merge?.fastForward()];
    });
    expect(methods).toEqual([
        [true, false, false],
        [false, true, false],
        [false, false, true],
    ]);
    const trains = read(
        asked,
        lab({ merge_trains_enabled: true, merge_train_enforcement: 'enforce_with_owner_override' }),
    )?.mergeTrains();
    expect([trains?.enabled(), trains?.enforced()]).toEqual([true, true]);
});

test("a file's bytes are shown by their length alone, and run as any flow", async () => {
    const reading = raw(Api.gitlab().repository('acme/app'), 'a.txt');
    const answered: HttpResponse = { status: 200, headers: [['ETag', '"7"']], body: 'token = x' };
    const found = await reading.run(() => Promise.resolve(answered));
    expect(JSON.stringify(found)).toBe('{"content":"9 bytes","etag":"\\"7\\""}');
    expect(inspect(found)).not.toContain('token');
});

test("a file's bytes answered as bytes are read as they are", () => {
    const reading = raw(Api.codeberg().repository('acme/app'), 'a.bin');
    reading.start();
    const step = reading.answer({ status: 200, headers: [], body: new Uint8Array([0, 255]) });
    const found = step.act === 'done' ? step.found : undefined;
    expect(found?.content()).toEqual(new Uint8Array([0, 255]));
});

test("a file's bytes are read again by any client, and found unchanged", async () => {
    const reading = raw(Api.codeberg().repository('acme/app'), 'a.bin').conditional('"7"');
    const unchanged: HttpResponse = { status: 304, headers: [], body: '' };
    expect(await reading.run(() => Promise.resolve(unchanged))).toBe('unchanged');
});

test("what a caller changes in a file's bytes, or in the bytes it was answered, is not the file's", () => {
    const reading = raw(Api.codeberg().repository('acme/app'), 'a.bin');
    reading.start();
    const answered = new Uint8Array([1, 2]);
    const step = reading.answer({ status: 200, headers: [], body: answered });
    const found = step.act === 'done' ? step.found : undefined;
    answered.fill(0);
    found?.content().fill(0);
    expect(found?.content()).toEqual(new Uint8Array([1, 2]));
});

test("a group's issues are polled for those changed since the mark", () => {
    const listing = groupIssues(Api.gitlab().organization('acme'), 'all');
    const poll = listing.readBack(new Cursor(undefined, 1_767_398_400_000_000_000n), 1);
    expect(poll.start().url.expose()).toBe(
        'https://gitlab.com/api/v4/groups/acme/issues?state=all&order_by=updated_at&sort=desc&per_page=100&updated_after=2026-01-03T00:00:00Z',
    );
});
