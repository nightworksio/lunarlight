import { inspect } from 'node:util';

import {
    Api,
    Change,
    Committed,
    type HttpResponse,
    type Repository,
    Revision,
} from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { describe, expect, test } from 'vitest';

import { kindOf } from '../../forge/test/thrown.ts';
import { createOrphanBranch } from '../src/index.ts';

/** The repository `a/b` of `api`. */
function ab(api: Api): Repository {
    return api.repository('a/b');
}

/** A response of `status` and `body`. */
function response(status: number, body: string): HttpResponse {
    return { status, headers: [], body };
}

const TWO = Change.new('Start').create('a', '1').create('dir/b', '2');

describe('a branch made with no history', () => {
    test('is made with any client', async () => {
        const answers = [
            '{"sha":"b1"}',
            '{"sha":"b2"}',
            '{"sha":"t1"}',
            '{"sha":"c1"}',
            '{"ref":"refs/heads/state","object":{"sha":"c1"}}',
        ];
        const asked: string[] = [];
        const made = await createOrphanBranch(ab(Api.github()), 'state', TWO).run((request) => {
            asked.push(request.url.expose());
            return Promise.resolve(response(201, answers[asked.length - 1] ?? ''));
        });
        expect(made).toBeInstanceOf(Committed);
        expect(made.commit()).toBe('c1');
        expect(asked.at(-1)).toBe('https://api.github.com/repos/a/b/git/refs');
    });

    test('asks again from its first request where it is started again', () => {
        const flow = createOrphanBranch(ab(Api.github()), 'state', TWO);
        flow.start();
        flow.answer(response(201, '{"sha":"b0"}'));
        expect(exposedBody(flow.start())).toContain('MQ==');
        flow.answer(response(201, '{"sha":"b1"}'));
        const tree = flow.answer(response(201, '{"sha":"b2"}'));
        expect(tree.act === 'send' ? exposedBody(tree.request) : undefined).toBe(
            '{"tree":[{"mode":"100644","path":"a","sha":"b1","type":"blob"},' +
                '{"mode":"100644","path":"dir/b","sha":"b2","type":"blob"}]}',
        );
        const lab = createOrphanBranch(ab(Api.gitlab()), 'state', TWO);
        const read = lab.start();
        expect(lab.answer(response(200, '{"empty_repo":true}')).act).toBe('send');
        expect(lab.start().url.expose()).toBe(read.url.expose());
    });

    test("shows no file's content", () => {
        const change = Change.new('m').create('a', 'hunter2');
        const first = createOrphanBranch(ab(Api.github()), 'state', change).start();
        expect(inspect(first)).not.toContain('aHVudGVyMg');
        expect(exposedBody(first)).toContain('aHVudGVyMg');
    });

    test('is refused where the repository is not read as one', () => {
        for (const [api, body] of [
            [Api.gitlab(), '{"empty_repo":null}'],
            [Api.codeberg(), '{"empty":"yes"}'],
        ] as const) {
            const flow = createOrphanBranch(ab(api), 'state', TWO);
            flow.start();
            expect(kindOf(() => flow.answer(response(200, body)))).toBe('malformed');
            flow.start();
            expect(kindOf(() => flow.answer(response(403, '')))).toBe('forbidden');
        }
    });

    test('takes no change that replaces or removes a file', () => {
        const repository = ab(Api.codeberg());
        const replaced = Change.new('m').update('a', '1', new Revision('r'));
        expect(kindOf(() => createOrphanBranch(repository, 'state', replaced))).toBe('conflict');
        const twice = Change.new('m').create('a', '1').create('a', '2');
        expect(kindOf(() => createOrphanBranch(repository, 'state', twice))).toBe('too_many');
        const bad = Change.new('m').create('a', '1').update('b', '2', new Revision(''));
        expect(kindOf(() => createOrphanBranch(repository, 'state', bad))).toBe('bad_name');
        // GitHub refuses a name git gives no branch as it refuses a branch that is there, so it is
        // refused before.
        const one = Change.new('m').create('a', '1');
        for (const name of ['state.lock', 'a..b', 'x~1', 'a b', 'a//b']) {
            expect(
                kindOf(() => createOrphanBranch(repository, name, one)),
                name,
            ).toBe('bad_name');
        }
    });
});
