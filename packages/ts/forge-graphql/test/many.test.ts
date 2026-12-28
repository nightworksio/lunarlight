import { describe, expect, test } from 'vitest';

import { Api, File } from '@nightworksio/lunarlight-forge';

import { kindOf } from '../../forge/test/thrown.ts';
import { MOST_TEXTS, readFiles } from '../src/index.ts';

const github = Api.github().repository('acme/app');

/** `count` paths, each of its own. */
function paths(count: number): string[] {
    return Array.from({ length: count }, (_, at) => `p/${String(at)}`);
}

/** The answer that holds the file `f0` as `entry` changes a plain one. */
function answering(entry: object, blob: object = {}): string {
    const object = { oid: 's', text: 'one', isBinary: false, isTruncated: false, byteSize: 3 };
    const f0 = { type: 'blob', mode: 0o100644, object: { ...object, ...blob }, ...entry };
    return JSON.stringify({ data: { repository: { object: { f0 } } } });
}

describe('many files read at one commit', () => {
    test('is one repeatable query of as many files as a query reads', () => {
        const request = readFiles(github, 'c0ffee', paths(MOST_TEXTS)).start();
        expect([request.method, request.url.expose(), request.repeatable]).toEqual([
            'POST',
            'https://api.github.com/graphql',
            true,
        ]);
        expect(kindOf(() => readFiles(github, 'main', paths(MOST_TEXTS + 1)))).toBe('too_many');
        expect(kindOf(() => readFiles(github, 'main', []))).toBe('empty');
    });

    test('takes from the query a plain file it holds whole alone', () => {
        const after = (body: string): unknown => {
            const flow = readFiles(github, 'main', ['a']);
            flow.start();
            const step = flow.answer({ status: 200, headers: [], body });
            return step.act === 'done' ? step.found : step.request.url.expose();
        };
        const [file] = after(answering({})) as [File];
        expect([file.path(), file.sha(), file.revision().asStr(), file.etag()]).toEqual([
            'a',
            's',
            's',
            undefined,
        ]);
        expect(file.content()).toEqual(new TextEncoder().encode('one'));
        const rest = 'https://api.github.com/repos/acme/app/contents/a?ref=main';
        for (const body of [
            answering({ type: 'tree' }),
            answering({ mode: 0o120000 }),
            answering({ mode: null }),
            answering({}, { isBinary: true }),
            answering({}, { isTruncated: true }),
            answering({}, { byteSize: 4 }),
            answering({}, { oid: null }),
            answering({ object: null }),
        ]) {
            expect(after(body), body).toBe(rest);
        }
    });

    test('started again, reads every file again', async () => {
        const flow = readFiles(Api.gitlab().repository('acme/app'), 'main', ['a', 'b']);
        flow.start();
        flow.answer({ status: 404, headers: [], body: null });
        const asked: string[] = [];
        const found = await flow.run((request) => {
            asked.push(request.url.expose());
            return Promise.resolve({ status: 404, headers: [], body: null });
        });
        expect(found).toEqual(['nothing', 'nothing']);
        expect(asked).toHaveLength(2);
    });
});
