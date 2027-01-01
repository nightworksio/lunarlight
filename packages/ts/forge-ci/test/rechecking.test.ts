import { describe, expect, test } from 'vitest';

import { headerIn } from '@nightworksio/lunarlight-http';

import { Api, type HttpResponse, Limits, Validators } from '@nightworksio/lunarlight-forge';

import { driven } from '../../tools/flows.ts';
import { CheckValidators, type Rechecking, checksRelisted } from '../src/index.ts';

/** A page answered with the ETag `etag`. */
function page(etag: string, body: string): HttpResponse {
    return { status: 200, headers: [['ETag', etag]], body };
}

const UNCHANGED: HttpResponse = { status: 304, headers: [], body: '' };
const GONE: HttpResponse = { status: 404, headers: [], body: '' };

const RUN = '{"check_runs":[{"name":"build","status":"queued"}]}';
const NO_RUNS = '{"check_runs":[]}';
const STATUSES = '{"statuses":[{"context":"ci","state":"success"}]}';
const NO_STATUSES = '{"statuses":[]}';

const RUNS = 'https://api.github.com/repos/a/b/commits/c/check-runs?per_page=100';
const STATUS = 'https://api.github.com/repos/a/b/commits/c/status?per_page=100';

/** The validators of one page of check runs and one of statuses. */
const KNOWN = new CheckValidators([new Validators('"r1"')], [new Validators('"s1"')]);

/**
 * What `rechecking` finds over `answers`: `unchanged`, or the names of the checks it lists,
 * whether they are whole, and the ETags of the pages of each listing; and each request it asked,
 * its URL and its `If-None-Match`.
 */
function read(rechecking: Rechecking, answers: readonly HttpResponse[]): [unknown, unknown] {
    const ran = driven(rechecking, answers[Symbol.iterator]());
    const asked = ran.sent.map((request) => [
        request.url.expose(),
        headerIn(request, 'If-None-Match')?.expose(),
    ]);
    if (ran.came === undefined) {
        throw new Error('it asked for more than was answered');
    }
    if ('failed' in ran.came) {
        throw ran.came.failed as Error;
    }
    const found = ran.came.found;
    if (found === undefined || found === 'unchanged') {
        return [found, asked];
    }
    const tags = (pages: readonly Validators[]) => pages.map((one) => one.etag);
    return [
        [
            found.listed.items().map((check) => check.name()),
            found.listed.whole(),
            tags(found.validators.runs()),
            tags(found.validators.statuses()),
        ],
        asked,
    ];
}

const github = () => Api.github().repository('a/b').checks('c');

describe("a commit's checks asked again by their validators", () => {
    test('checks whose pages did not change are unchanged, on every run', () => {
        const rechecking = checksRelisted(github(), KNOWN);
        for (let time = 0; time < 2; time += 1) {
            expect(
                read(rechecking, [
                    UNCHANGED,
                    page('"r2"', NO_RUNS),
                    UNCHANGED,
                    page('"s2"', NO_STATUSES),
                ]),
            ).toEqual([
                'unchanged',
                [
                    [RUNS, '"r1"'],
                    [`${RUNS}&page=2`, undefined],
                    [STATUS, '"s1"'],
                    [`${STATUS}&page=2`, undefined],
                ],
            ]);
        }
    });

    test('listings that ended with the pages named ask for none past them, on every run', () => {
        const rechecking = checksRelisted(github(), KNOWN).ended();
        for (let time = 0; time < 2; time += 1) {
            expect(read(rechecking, [UNCHANGED, UNCHANGED])).toEqual([
                'unchanged',
                [
                    [RUNS, '"r1"'],
                    [STATUS, '"s1"'],
                ],
            ]);
        }
    });

    test('check runs that changed read the statuses whole', () => {
        expect(
            read(checksRelisted(github(), KNOWN), [page('"r2"', RUN), page('"s2"', STATUSES)]),
        ).toEqual([
            [['build', 'ci'], true, ['"r2"'], ['"s2"']],
            [
                [RUNS, '"r1"'],
                [STATUS, undefined],
            ],
        ]);
    });

    test('statuses that changed read the check runs whole', () => {
        expect(
            read(checksRelisted(github(), KNOWN), [
                UNCHANGED,
                page('"r9"', NO_RUNS),
                page('"s2"', STATUSES),
                page('"r2"', RUN),
            ]),
        ).toEqual([
            [['build', 'ci'], true, ['"r2"'], ['"s2"']],
            [
                [RUNS, '"r1"'],
                [`${RUNS}&page=2`, undefined],
                [STATUS, '"s1"'],
                [RUNS, undefined],
            ],
        ]);
    });

    test('no commit is found by its first listing, and lists nothing after it', async () => {
        expect(read(checksRelisted(github(), KNOWN), [GONE])[0]).toBeUndefined();
        expect(
            read(checksRelisted(github(), KNOWN), [
                UNCHANGED,
                page('"r9"', NO_RUNS),
                GONE,
                page('"r2"', RUN),
            ])[0],
        ).toEqual([['build'], true, ['"r2"'], []]);
        expect(() => read(checksRelisted(github(), KNOWN), [{ ...GONE, status: 403 }])).toThrow(
            expect.objectContaining({ kind: 'forbidden' }),
        );
        const found = await checksRelisted(github(), new CheckValidators()).run(() =>
            Promise.resolve(page('"x"', NO_RUNS)),
        );
        expect(found === 'unchanged' ? undefined : found?.listed.items()).toEqual([]);
    });

    test('elsewhere the statuses alone are asked again', () => {
        const gitlab = Api.gitlab().repository('a/b');
        const statuses =
            'https://gitlab.com/api/v4/projects/a%2Fb/repository/commits/c/statuses?per_page=100';
        expect(
            read(checksRelisted(gitlab.checks('c'), KNOWN), [UNCHANGED, page('"s2"', '[]')]),
        ).toEqual([
            'unchanged',
            [
                [statuses, '"s1"'],
                [`${statuses}&page=2`, undefined],
            ],
        ]);
        expect(read(checksRelisted(gitlab.checks('c'), KNOWN), [GONE])[0]).toBeUndefined();
        const job = '[{"name":"test","status":"failed"}]';
        expect(
            read(checksRelisted(gitlab.checks('c'), new CheckValidators()), [page('"p"', job)])[0],
        ).toEqual([['test'], true, [], ['"p"']]);
    });

    test('checks stopped by the limits are not whole', () => {
        const limited = Api.github().limits(new Limits().page(1).pages(1)).repository('a/b');
        const [found] = read(checksRelisted(limited.checks('c'), new CheckValidators()), [
            page('"r"', RUN),
            page('"s"', STATUSES),
        ]);
        expect(found).toEqual([['build', 'ci'], false, ['"r"'], ['"s"']]);
    });
});
