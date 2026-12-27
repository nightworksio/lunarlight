// What of a tag is left to ask, by what the forge that named it said.
import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { expect, test } from 'vitest';

import { Api, Tag } from '../src/index.ts';
import { Moment } from '../src/moment.ts';

const SHA = '0123456789abcdef0123456789abcdef01234567';
const OBJECT = '7a90000000000000000000000000000000000002';
const created = Moment.of(new Date('2026-01-01T00:00:00Z'));
const github = Api.github().repository('a/b');
const forgejo = Api.codeberg().repository('a/b');
const commit = { kind: 'commit', id: SHA } as const;

/** What completing the tag `said` on `asked` asks first, below its repository. */
function first(asked: typeof github, said: Partial<ConstructorParameters<typeof Tag>[0]>): unknown {
    const reading = asked.completeTag(new Tag({ name: 'v1', target: commit, ...said }));
    return reading?.start().url.expose().split('/a/b').at(-1);
}

test('no more is asked of a tag than it lacks', () => {
    // GitHub's listing says a commit alone, and a lightweight tag read whole when it was made.
    expect(first(github, {})).toBe('/git/ref/tags/v1');
    expect(first(github, { committed: created })).toBeUndefined();
    expect(first(github, { target: { kind: 'blob', id: SHA } })).toBeUndefined();
    // A batch names the object, and in full what it says.
    expect(first(github, { object: OBJECT })).toBe(`/git/tags/${OBJECT}`);
    expect(first(github, { object: OBJECT, created })).toBeUndefined();
    const nested = { target: { kind: 'tag', id: SHA }, object: OBJECT } as const;
    expect(first(github, nested)).toBe(`/git/tags/${OBJECT}`);
    expect(first(github, { ...nested, created })).toBe(`/git/tags/${SHA}`);
    const unsaid = { target: { kind: 'unsaid', id: SHA }, object: OBJECT, created } as const;
    expect(first(forgejo, unsaid)).toBe(`/git/tags/${OBJECT}`);
    expect(first(forgejo, {})).toBeUndefined();
    const gitlab = Api.gitlab().repository('a/b');
    expect(gitlab.completeTag(new Tag({ name: 'v1', ...nested }))).toBeUndefined();
    expect(gitlab.completeTag(new Tag({ name: 'v1', target: commit }))).toBeUndefined();
});

test('a tag followed on keeps what its first object said, and nothing of the next', async () => {
    const inner = {
        message: 'inner',
        tagger: { date: '2025-01-01T00:00:00Z' },
        object: { type: 'commit', sha: SHA },
    };
    const answered: HttpResponse = { status: 200, headers: [], body: JSON.stringify(inner) };
    const send = () => Promise.resolve(answered);
    const said = { name: 'v1', target: { kind: 'tag', id: SHA }, object: OBJECT } as const;
    const onward = await github.completeTag(new Tag({ ...said, created }))?.run(send);
    expect([onward?.commit(), onward?.message(), onward?.created()]).toEqual([
        SHA,
        undefined,
        created,
    ]);
    // Read from its first object, that object's words are the tag's.
    const whole = await github.completeTag(new Tag(said))?.run(send);
    expect([whole?.message(), whole?.created()?.toString()]).toEqual([
        'inner',
        '2025-01-01T00:00:00Z',
    ]);
});
