// A member the Rust crate's types name is refused written twice, as serde refuses a field written
// twice, and every member they name is read as the type it names, the ones nothing is kept of too.
// A member none names is passed over however often it is written, and a value read whole, as the
// crate reads one into a `serde_json::Value`, keeps the last of a member written twice.
import { expect, test } from 'vitest';

import { Account, Commit, ForgeError, Issue, Requiring } from '../src/index.ts';
import { hubInfo } from '../src/info.ts';
import { permissions } from '../src/permissions.ts';
import { items, lastIn, maybeFlag, members, root, textIn } from '../src/read.ts';
import { kindOf } from './thrown.ts';

/** An issue as GitHub writes one, with `more` written after what it says. */
function issue(more = ''): string {
    return `{"number":1,"title":"t","html_url":"u","state":"open","created_at":"2026-01-01T00:00:00Z"${more}}`;
}

test('a member that is read is refused written twice, and one that is not is passed over', () => {
    expect(Issue.one('github', issue())?.title()).toBe('t');
    expect(Issue.one('github', issue(',"other":1,"other":2'))?.title()).toBe('t');
    expect(kindOf(() => Issue.one('github', issue(',"title":"u"')))).toBe('malformed');
    expect(kindOf(() => Issue.one('github', `{"title":"u",${issue().slice(1)}`))).toBe('malformed');
    // A member written once among others written twice is read.
    const found = members(root('{"a":1,"b":2,"a":3}'));
    expect(found.get('b')?.said).toBe('2');
    expect(found.get('c')).toBeUndefined();
    expect(kindOf(() => found.get('a'))).toBe('malformed');
    expect(kindOf(() => members(root('[]')))).toBe('malformed');
});

/** The member a refusal of `read` says did not read, and what its message says. */
function detailOf(read: () => unknown): string | undefined {
    try {
        read();
    } catch (error) {
        if (error instanceof ForgeError) {
            const { detail } = error;
            const said = detail === undefined ? '' : `: \`${detail}\` did not read`;
            expect(error.message).toBe(`${new ForgeError('malformed').message}${said}`);
            return detail;
        }
    }
    throw new Error('the answer was read');
}

test('a refusal names the member that did not read, and never what the answer holds', () => {
    const read = (written: string) => () => Issue.one('github', written);
    const plain = issue();
    expect(detailOf(read(plain.replace('"title":"t",', '')))).toBe('title');
    expect(detailOf(read(plain.replace('"title":"t"', '"title":null')))).toBe('title');
    expect(detailOf(read(plain.replace('"title":"t"', '"title":["s3cret"]')))).toBe('title');
    expect(detailOf(read(plain.replace('"number":1', '"number":-1')))).toBe('number');
    expect(detailOf(read(issue(',"title":"u"')))).toBe('title');
    expect(detailOf(read(issue(',"user":"s3cret"')))).toBe('user');
    expect(detailOf(read(issue(',"user":{}')))).toBe('login');
    expect(detailOf(read(issue(',"labels":"s3cret"')))).toBe('labels');
    expect(detailOf(read(issue(',"labels":["s3cret"]')))).toBe('labels');
    expect(detailOf(read(issue(',"labels":[{"name":7}]')))).toBe('name');
    // No one member is at fault, or the answer is no JSON.
    expect(detailOf(read('["s3cret"]'))).toBeUndefined();
    expect(detailOf(read('{'))).toBeUndefined();
    expect(detailOf(() => items(root('[1]')).map(textIn))).toBeUndefined();
    // What one says is read after it is.
    expect(detailOf(read(plain.replace('2026-01-01T00:00:00Z', 'then')))).toBeUndefined();
});

test('a value of a map is named by the member the map is, as its own key is the answer s', () => {
    const properties = (set: string) => () =>
        hubInfo('github', root(`{"full_name":"acme/app","custom_properties":${set}}`));
    expect(detailOf(properties('{"s3cret":7}'))).toBe('custom_properties');
    expect(detailOf(properties('{"s3cret":[7]}'))).toBe('custom_properties');
    expect(detailOf(properties('7'))).toBe('custom_properties');
    const granted = (set: string) => () => permissions(members(root(`{"permissions":${set}}`)));
    expect(detailOf(granted('{"s3cret":7}'))).toBe('permissions');
    expect(detailOf(granted('null'))).toBe('permissions');
    expect(detailOf(() => maybeFlag(members(root('{"on":1}')), 'on'))).toBe('on');
});

test("the account GitHub matched a commit's author to is read whole, its kind too", () => {
    const commit = (author: string): string =>
        `{"sha":"s","commit":{"message":"m"},"author":${author}}`;
    expect(Commit.one('github', commit('{"login":"ana","type":"User"}')).login()).toBe('ana');
    for (const nobody of ['null', '{}', '{"login":null}']) {
        expect(Commit.one('github', commit(nobody)).authorAccount()).toBeUndefined();
        expect(Commit.one('github', commit(nobody)).login()).toBeUndefined();
    }
    const both = Commit.one(
        'github',
        '{"sha":"s","commit":{"message":"m"},"author":{"login":"ana","id":3},"committer":{"login":"web-flow","id":7}}',
    );
    expect([both.authorAccount()?.id(), both.committerAccount()?.id()]).toEqual([3, 7]);
    expect([Account.named('ci[bot]').bot(), Account.named('ana').bot()]).toEqual([true, false]);
    expect(Account.named('ana').id()).toBeUndefined();
    for (const author of [
        '{"login":"ana","type":"User","type":"Bot"}',
        '{"login":"ana","type":5}',
        '{"type":"User"}',
        '{"id":3}',
    ]) {
        expect(kindOf(() => Commit.one('github', commit(author)))).toBe('malformed');
    }
});

test('a rule of another type is set with anything, its parameters written once, and one of required checks named without them requires none', () => {
    expect(Requiring.rules('[{"type":"deletion","parameters":[1,{"a":1,"a":2}]}]')).toEqual([
        [],
        1,
    ]);
    expect(Requiring.rules('[{"type":"deletion"},{"type":"deletion","parameters":null}]')).toEqual([
        [],
        2,
    ]);
    expect(
        kindOf(() => Requiring.rules('[{"type":"deletion","parameters":{},"parameters":{}}]')),
    ).toBe('malformed');
    for (const parameters of ['', ',"parameters":null']) {
        expect(Requiring.rules(`[{"type":"required_status_checks"${parameters}}]`)).toEqual([
            [],
            1,
        ]);
    }
});

test('a value read whole keeps the last of a member written twice', () => {
    const value = root('{"a":1,"b":2,"a":3}');
    expect(lastIn(value, 'a')?.said).toBe('3');
    expect(lastIn(value, 'b')?.said).toBe('2');
    expect(lastIn(value, 'c')).toBeUndefined();
    expect(lastIn(root('["a"]'), 'a')).toBeUndefined();
});
