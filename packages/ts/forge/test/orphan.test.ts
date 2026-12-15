import { inspect } from 'node:util';

import { exposedBody } from '@nightworksio/lunarlight-http';
import { describe, expect, test } from 'vitest';

import {
    Api,
    Change,
    Committed,
    type HttpRequest,
    type HttpResponse,
    Revision,
    type Step,
} from '../src/index.ts';
import { kindOf } from './thrown.ts';

/** The request `step` sends. */
function sent(step: Step<unknown>): HttpRequest {
    if (step.act !== 'send') {
        throw new TypeError('the flow sends no request');
    }
    return step.request;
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
        const made = await Api.github()
            .repository('a/b')
            .createOrphanBranch('state', TWO)
            .run((request) => {
                asked.push(request.url.expose());
                return Promise.resolve(response(201, answers[asked.length - 1] ?? ''));
            });
        expect(made).toBeInstanceOf(Committed);
        expect(made.commit()).toBe('c1');
        expect(asked.at(-1)).toBe('https://api.github.com/repos/a/b/git/refs');
    });

    test('asks again from its first request where it is started again', () => {
        const flow = Api.github().repository('a/b').createOrphanBranch('state', TWO);
        flow.start();
        flow.answer(response(201, '{"sha":"b0"}'));
        expect(exposedBody(flow.start())).toContain('MQ==');
        flow.answer(response(201, '{"sha":"b1"}'));
        const tree = sent(flow.answer(response(201, '{"sha":"b2"}')));
        expect(exposedBody(tree)).toBe(
            '{"tree":[{"mode":"100644","path":"a","sha":"b1","type":"blob"},' +
                '{"mode":"100644","path":"dir/b","sha":"b2","type":"blob"}]}',
        );
        const lab = Api.gitlab().repository('a/b').createOrphanBranch('state', TWO);
        const read = lab.start();
        sent(lab.answer(response(200, '{"empty_repo":true}')));
        expect(lab.start().url.expose()).toBe(read.url.expose());
    });

    test("shows no file's content", () => {
        const change = Change.new('m').create('a', 'hunter2');
        const first = Api.github().repository('a/b').createOrphanBranch('state', change).start();
        expect(inspect(first)).not.toContain('aHVudGVyMg');
        expect(exposedBody(first)).toContain('aHVudGVyMg');
    });

    test('is refused where the repository is not read as one', () => {
        for (const [api, body] of [
            [Api.gitlab(), '{"empty_repo":null}'],
            [Api.codeberg(), '{"empty":"yes"}'],
        ] as const) {
            const flow = api.repository('a/b').createOrphanBranch('state', TWO);
            flow.start();
            expect(kindOf(() => flow.answer(response(200, body)))).toBe('malformed');
            flow.start();
            expect(kindOf(() => flow.answer(response(403, '')))).toBe('forbidden');
        }
    });

    test('takes no change that replaces or removes a file', () => {
        const repository = Api.codeberg().repository('a/b');
        const replaced = Change.new('m').update('a', '1', new Revision('r'));
        expect(kindOf(() => repository.createOrphanBranch('state', replaced))).toBe('conflict');
        const twice = Change.new('m').create('a', '1').create('a', '2');
        expect(kindOf(() => repository.createOrphanBranch('state', twice))).toBe('too_many');
        const bad = Change.new('m').create('a', '1').update('b', '2', new Revision(''));
        expect(kindOf(() => repository.createOrphanBranch('state', bad))).toBe('bad_name');
    });
});
