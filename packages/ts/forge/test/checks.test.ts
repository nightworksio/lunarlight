import { describe, expect, test } from 'vitest';

import {
    Api,
    CHECK_KINDS,
    CHECK_STATES,
    Check,
    type CheckState,
    type Forge,
    ForgeError,
    type HttpResponse,
    Kept,
    Limits,
    Listed,
    On,
    Required,
} from '../src/index.ts';
import { driven } from '../../tools/flows.ts';
import { kindOf } from './thrown.ts';

/** A response of `status` and `body`. */
function response(status: number, body: string): HttpResponse {
    return { status, headers: [], body };
}

/** A client that answers each request with the next of `bodies`. */
function answering(...bodies: string[]): () => Promise<HttpResponse> {
    return () => Promise.resolve(response(200, bodies.shift() ?? ''));
}

describe('what CI said', () => {
    test("each forge's status is read into one state", () => {
        const states: [Forge, string, boolean, CheckState][] = [
            ['github', 'success', false, 'passed'],
            ['github', 'failure', false, 'failed'],
            ['github', 'error', false, 'failed'],
            ['github', 'pending', false, 'pending'],
            ['github', 'skipped', false, 'pending'],
            ['github', 'warning', false, 'pending'],
            ['forgejo', 'warning', false, 'passed'],
            ['forgejo', 'failed', false, 'pending'],
            ['gitlab', 'skipped', false, 'passed'],
            ['gitlab', 'failed', true, 'failed'],
            ['gitlab', 'canceled', false, 'failed'],
            ['gitlab', 'manual', false, 'pending'],
            ['gitlab', 'manual', true, 'passed'],
            ['gitlab', 'failure', false, 'failed'],
            ['gitlab', 'warning', false, 'pending'],
        ];
        for (const [forge, said, allowed, state] of states) {
            const body =
                forge === 'gitlab'
                    ? JSON.stringify([{ name: 'x', status: said, allow_failure: allowed }])
                    : JSON.stringify({ statuses: [{ context: 'x', state: said }] });
            const [[check]] = Check.statuses(forge, body);
            expect([check?.state(), check?.allowedToFail()], `${forge} ${said}`).toEqual([
                state,
                allowed,
            ]);
        }
        const [[forgejo]] = Check.statuses(
            'forgejo',
            '{"statuses":[{"context":"x","status":"success"}]}',
        );
        expect([forgejo?.said(), forgejo?.state()]).toEqual(['success', 'passed']);
        for (const body of [
            '{"statuses":[{"context":"x","state":"a","status":"b"}]}',
            '{"statuses":[{"context":"x"}]}',
        ]) {
            expect(kindOf(() => Check.statuses('github', body))).toBe('malformed');
        }
        expect(CHECK_STATES).toEqual(['pending', 'passed', 'failed']);
        expect(CHECK_KINDS).toEqual(['run', 'status']);
    });

    test('a check is numbered by the id its forge gives it, where it gives one', () => {
        const [[run]] = Check.runs('{"check_runs":[{"id":4,"name":"x","status":"queued"}]}');
        const [[status]] = Check.statuses(
            'github',
            '{"statuses":[{"id":5,"context":"x","state":"success"}]}',
        );
        const [[job, unnumbered]] = Check.statuses(
            'gitlab',
            '[{"id":6,"name":"x","status":"success"},{"name":"y","status":"success"}]',
        );
        expect([run?.id(), status?.id(), job?.id(), unnumbered?.id()]).toEqual([
            4,
            5,
            6,
            undefined,
        ]);
        for (const id of ['-1', '9007199254740992', '"4"']) {
            const body = `{"check_runs":[{"id":${id},"name":"x","status":"queued"}]}`;
            expect(
                kindOf(() => Check.runs(body)),
                id,
            ).toBe('malformed');
        }
    });

    test('a branch names its head, its protection and its merge queue', async () => {
        const required = await Api.github()
            .repository('a/b')
            .requiredChecks('main')
            .run(
                answering(
                    '{"name":"main","commit":{"sha":"c1"},"protected":true}',
                    `[{"type":"required_status_checks"},
                      {"type":"merge_queue","parameters":{"merge_method":"SQUASH","grouping_strategy":"ALLGREEN"}},
                      {"type":"merge_queue","parameters":{"merge_method":"MERGE"}},
                      {"type":"pull_request","parameters":[1]}]`,
                ),
            );
        expect([
            required?.checks(),
            required?.head(),
            required?.protected(),
            required?.mergeQueue(),
            required?.mergeQueueMethod(),
        ]).toEqual([[], 'c1', true, true, 'squash']);
        const queued = async (rules: string) =>
            Api.github().repository('a/b').requiredChecks('main').run(answering('{}', rules));
        for (const [rules, method] of [
            ['[{"type":"merge_queue"}]', undefined],
            ['[{"type":"merge_queue","parameters":{"merge_method":"REBASE"}}]', 'rebase'],
            ['[{"type":"merge_queue","parameters":{"merge_method":"FAST_FORWARD"}}]', undefined],
        ] as const) {
            const found = await queued(rules);
            expect([found?.mergeQueue(), found?.mergeQueueMethod(), found?.head()], rules).toEqual([
                true,
                method,
                undefined,
            ]);
        }
        for (const rules of [
            '[{"type":"merge_queue","parameters":[]}]',
            '[{"type":"merge_queue","parameters":{"merge_method":1}}]',
            '[{"type":"merge_queue","parameters":{"required_status_checks":1}}]',
            '[{"type":"required_status_checks","parameters":{}}]',
            '[{"type":"required_status_checks","parameters":{"required_status_checks":[],"merge_method":1}}]',
        ]) {
            await expect(queued(rules), rules).rejects.toMatchObject({ kind: 'malformed' });
        }
        const gitlab = await Api.gitlab()
            .repository('a/b')
            .requiredChecks('main')
            .run(
                answering(
                    '{"name":"main","commit":{"id":"c2"},"protected":true}',
                    '{"merge_trains_enabled":true}',
                ),
            );
        expect([gitlab?.head(), gitlab?.protected(), gitlab?.mergeQueue()]).toEqual([
            'c2',
            true,
            true,
        ]);
        const forgejo = await Api.codeberg()
            .repository('a/b')
            .requiredChecks('main')
            .run(answering('{"commit":{"id":"c3"},"protected":false}'));
        expect([forgejo?.head(), forgejo?.protected(), forgejo?.mergeQueue()]).toEqual([
            'c3',
            false,
            false,
        ]);
        expect([new Required().mergeQueueMethod(), new Required().protected()]).toEqual([
            undefined,
            false,
        ]);
    });

    test('what is required is whole unless its rules were cut', async () => {
        const rules = '[{"type":"merge_queue"}]';
        for (const [pages, answers] of [
            [1, ['{}', rules]],
            [2, ['{}', rules, '[]']],
        ] as const) {
            const found = await Api.github()
                .limits(new Limits().page(1).pages(pages))
                .repository('a/b')
                .requiredChecks('main')
                .run(answering(...answers));
            expect([found?.whole(), found?.mergeQueue()]).toEqual([pages === 2, true]);
        }
        expect(new Required().whole()).toBe(true);
    });

    test('every flow is run with any client', async () => {
        const checks = await Api.github()
            .repository('a/b')
            .checks('main')
            .run(
                answering(
                    '{"check_runs":[{"name":"a","status":"completed","conclusion":"skipped"}]}',
                    '{"statuses":[]}',
                ),
            );
        expect(checks).toBeInstanceOf(Listed);
        expect(checks?.items()[0]?.state()).toBe('passed');
        const required = await Api.codeberg()
            .repository('a/b')
            .requiredChecks('main')
            .run(answering('{"enable_status_check":true,"status_check_contexts":["c"]}'));
        expect(required).toBeInstanceOf(Required);
        expect(required?.checks()).toEqual(['c']);
        expect(new Required().pipeline()).toBe(false);
        const kept = await Api.gitlab()
            .repository('a/b')
            .keepComment(On.issue(1), 'bot', 'r', 't')
            .run(answering('[]', '{"id":1,"body":"t","created_at":"2026-01-01T00:00:00Z"}'));
        expect(kept).toBeInstanceOf(Kept);
        expect([kept?.name(), kept?.item().id()]).toEqual(['made', 1]);
    });

    test('many required checks are read in time linear in their count', async () => {
        const names = Array.from({ length: 50_000 }, (_, n) => `"c${n}"`).join(',');
        const body = `{"enable_status_check":true,"status_check_contexts":[${names},${names}]}`;
        const flow = Api.codeberg().repository('a/b').requiredChecks('main');
        for (const run of [1, 2]) {
            const checks = (await flow.run(answering(body)))?.checks() ?? [];
            expect([checks.length, checks[0], checks[49_999]], String(run)).toEqual([
                50_000,
                'c0',
                'c49999',
            ]);
        }
    });

    test('a marker is one an HTML comment holds whole', () => {
        const github = Api.github().repository('a/b');
        for (const marker of [
            '',
            ' ',
            'a--b',
            '-a',
            'a-',
            'a<b',
            'a>b',
            'a\nb',
            'a\rb',
            'm'.repeat(1025),
        ]) {
            expect(
                kindOf(() => github.keepComment(On.issue(1), 'bot', marker, 't')),
                marker,
            ).toBe('bad_name');
        }
        expect(kindOf(() => github.keepComment(On.issue(1), 'bot', 'é'.repeat(513), 't'))).toBe(
            'bad_name',
        );
        expect(
            github.keepComment(On.issue(1), 'bot', 'm'.repeat(1024), 't').start().url.expose(),
        ).toBe('https://api.github.com/repos/a/b/issues/1/comments?per_page=100');
        expect([On.pull(3).pull, On.pull(3).number]).toEqual([true, 3]);
        for (const number of [-1, 1.5, Number.MAX_SAFE_INTEGER + 1]) {
            expect(kindOf(() => github.keepComment(On.issue(number), 'bot', 'r', 't'))).toBe(
                'bad_name',
            );
        }
        expect(kindOf(() => github.keepComment(On.issue(1), 'bot', 'r', ' \t'))).toBe('empty');
        for (const author of ['', ' ', '\t\n']) {
            expect(
                kindOf(() => github.keepComment(On.issue(1), author, 'r', 't')),
                author,
            ).toBe('bad_name');
        }
    });
});

describe('a kept comment', () => {
    const hub = (id: number, login: string, body: string): string =>
        JSON.stringify({ id, body, user: { login }, created_at: '2026-01-01T00:00:00Z' });
    const asked = (limits: Limits, ...bodies: string[]): [string[], unknown] => {
        const flow = Api.github()
            .limits(limits)
            .repository('a/b')
            .keepComment(On.issue(1), 'bot', 'r', 'new');
        const { sent, came } = driven(flow, bodies.map((body) => response(200, body)).values());
        const urls = sent.map((request) => `${request.method} ${request.url.expose()}`);
        return [urls, came !== undefined && 'found' in came ? came.found : came?.failed];
    };

    test('found on a page reads no page after it', () => {
        const one = new Limits().page(1);
        const ours = `[${hub(1, 'bot', 'old\n\n<!-- r -->')}]`;
        const [urls, found] = asked(one, ours, hub(1, 'bot', 'new\n\n<!-- r -->'));
        expect(urls).toEqual([
            'GET https://api.github.com/repos/a/b/issues/1/comments?per_page=1',
            'PATCH https://api.github.com/repos/a/b/issues/comments/1',
        ]);
        expect((found as Kept<unknown>).name()).toBe('edited');
        const [later, edited] = asked(one, `[${hub(1, 'x', 'x')}]`, ours, hub(1, 'bot', 'new'));
        expect(later[1]).toBe(
            'GET https://api.github.com/repos/a/b/issues/1/comments?per_page=1&page=2',
        );
        expect((edited as Kept<unknown>).name()).toBe('edited');
    });

    test('is not made past the most a listing reads', () => {
        const [urls, refused] = asked(new Limits().page(1).pages(1), `[${hub(1, 'x', 'x')}]`);
        expect(urls).toHaveLength(1);
        expect(refused).toBeInstanceOf(ForgeError);
        expect((refused as ForgeError).kind).toBe('too_long');
    });
});

test("a run's and a status's states are read for the forge's families as a check's are", () => {
    expect([
        Check.stateOfRun('completed', 'success'),
        Check.stateOfRun('in_progress', undefined),
        Check.stateOfStatus('gitlab', 'manual', true),
        Check.stateOfStatus('github', 'error', false),
    ]).toEqual(['passed', 'pending', 'passed', 'failed']);
});
