// A member the Rust crate's types name is refused written twice, as serde refuses a field written
// twice, and every member they name is read as the type it names, the ones nothing is kept of too.
// A member none names is passed over however often it is written, and a value read whole, as the
// crate reads one into a `serde_json::Value`, keeps the last of a member written twice.
import { expect, test } from 'vitest';

import { Commit, Issue, Requiring } from '../src/index.ts';
import { lastIn, members, root } from '../src/read.ts';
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
