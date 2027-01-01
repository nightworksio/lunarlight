// What a check came to written on a commit: a status as each forge names its state, and GitHub's
// check run with its annotations, fifty to a request.
import {
    Api,
    type Flow,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    MOST_FILE_PATH,
    MOST_NAME,
    MOST_NUMBER,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { describe, expect, test } from 'vitest';

import { kindOf } from '../../forge/test/thrown.ts';
import { driven } from '../../tools/flows.ts';
import {
    ANNOTATION_LEVELS,
    AnnotateError,
    type Annotating,
    type Annotation,
    CONCLUSIONS,
    type CheckOutput,
    type CheckRunEdit,
    GITLAB_MOST_STATUS_TEXT,
    MOST_ANNOTATIONS,
    MOST_ANNOTATION_DETAILS,
    MOST_ANNOTATION_MESSAGE,
    MOST_ANNOTATION_TITLE,
    MOST_CHECK_SUMMARY,
    MOST_CHECK_TEXT,
    type NewCheckRun,
    type NewStatus,
    STATUS_STATES,
    createCheckRun,
    mostStatusText,
    setStatus,
    statusSaidOn,
    updateCheckRun,
} from '../src/index.ts';

const github: Repository = Api.github().repository('a/b');
const gitlab: Repository = Api.gitlab().repository('a/b');
const forgejo: Repository = Api.codeberg().repository('a/b');

/** A check run, as GitHub answers one made or changed. */
const RUN = JSON.stringify({
    id: 7,
    name: 'lint',
    head_sha: 'abc',
    status: 'completed',
    conclusion: 'failure',
    html_url: 'https://github.example/a/b/runs/7',
    details_url: 'https://ci.example/7',
    external_id: '',
});

/** An answer of `status` with `body`. */
function answer(status: number, body: string | null = RUN): HttpResponse {
    return { status, headers: [], body };
}

/** The method, the URL and the body, read as JSON, of `request`. */
function shown(request: HttpRequest): [string, string, unknown] {
    const body = exposedBody(request);
    return [
        request.method,
        request.url.expose(),
        body === undefined ? undefined : (JSON.parse(body as string) as unknown),
    ];
}

/** What `flow` finds of `answers`, each request it asked for, and what it threw where it failed. */
function ran<T>(
    flow: Flow<T>,
    answers: readonly HttpResponse[],
): { sent: readonly HttpRequest[]; found?: T; failed?: unknown } {
    const { sent, came } = driven(flow, answers[Symbol.iterator]());
    if (came === undefined) {
        throw new Error('it asked for more than was answered');
    }
    return 'failed' in came ? { sent, failed: came.failed } : { sent, found: came.found };
}

/** The refusal `flow` fails with over `answers`: its kind, its status and what the forge said. */
function refusal(flow: Flow<unknown>, answers: readonly HttpResponse[]): unknown[] {
    const { failed } = ran(flow, answers);
    if (!(failed instanceof ForgeError)) {
        throw new Error('it was not refused');
    }
    return [failed.kind, failed.status, failed.answered];
}

describe('a status set on a commit', () => {
    const full: NewStatus = {
        state: 'failed',
        context: 'ci/lint',
        description: '2 findings',
        targetUrl: 'https://ci.example/7',
    };

    test('is written as each forge names its state, or not at all', () => {
        expect(STATUS_STATES).toEqual([
            'pending',
            'running',
            'passed',
            'failed',
            'errored',
            'cancelled',
        ]);
        const hub = ['pending', undefined, 'success', 'failure', 'error', undefined];
        expect(STATUS_STATES.map((state) => statusSaidOn(state, 'github'))).toEqual(hub);
        expect(STATUS_STATES.map((state) => statusSaidOn(state, 'forgejo'))).toEqual(hub);
        expect(STATUS_STATES.map((state) => statusSaidOn(state, 'gitlab'))).toEqual([
            'pending',
            'running',
            'success',
            'failed',
            undefined,
            'canceled',
        ]);
        expect(GITLAB_MOST_STATUS_TEXT).toBe(255);
        expect(mostStatusText('gitlab')).toBe(255);
        expect(mostStatusText('github')).toBe(MOST_NAME);
        expect(mostStatusText('forgejo')).toBe(MOST_NAME);
    });

    test('is asked of each forge its own way', () => {
        const hub = {
            state: 'failure',
            context: 'ci/lint',
            description: '2 findings',
            target_url: 'https://ci.example/7',
        };
        expect(shown(setStatus(github, 'abc', full).start())).toEqual([
            'POST',
            'https://api.github.com/repos/a/b/statuses/abc',
            hub,
        ]);
        expect(shown(setStatus(forgejo, 'abc', full).start())).toEqual([
            'POST',
            'https://codeberg.org/api/v1/repos/a/b/statuses/abc',
            hub,
        ]);
        expect(shown(setStatus(gitlab, 'abc', full).start())).toEqual([
            'POST',
            'https://gitlab.com/api/v4/projects/a%2Fb/statuses/abc',
            {
                state: 'failed',
                name: 'ci/lint',
                description: '2 findings',
                target_url: 'https://ci.example/7',
            },
        ]);
        // A status that says where the check stands and no more sends that alone.
        expect(shown(setStatus(github, 'abc', { state: 'pending' }).start())[2]).toEqual({
            state: 'pending',
        });
        // A name in a path is one segment of it.
        expect(shown(setStatus(github, 'a/b', { state: 'passed' }).start())[1]).toBe(
            'https://api.github.com/repos/a/b/statuses/a%2Fb',
        );
        // An empty description is one a forge is asked to clear.
        const cleared = setStatus(github, 'abc', { state: 'pending', description: '' });
        expect(shown(cleared.start())[2]).toEqual({ state: 'pending', description: '' });
    });

    test('that no forge takes is refused before it is sent', () => {
        for (const sha of ['', '.', '..']) {
            expect(kindOf(() => setStatus(github, sha, { state: 'pending' }))).toBe('bad_name');
        }
        for (const [repository, state] of [
            [github, 'running'],
            [github, 'cancelled'],
            [forgejo, 'running'],
            [forgejo, 'cancelled'],
            [gitlab, 'errored'],
        ] as const) {
            expect(kindOf(() => setStatus(repository, 'abc', { state }))).toBe('unsupported');
        }
        for (const [repository, state] of [
            [gitlab, 'running'],
            [gitlab, 'cancelled'],
            [github, 'errored'],
            [forgejo, 'errored'],
        ] as const) {
            expect(kindOf(() => setStatus(repository, 'abc', { state }))).toBeUndefined();
        }
        const said = (status: Partial<NewStatus>, repository = github) =>
            kindOf(() => setStatus(repository, 'abc', { state: 'pending', ...status }));
        expect(said({ context: ' ' })).toBe('empty');
        expect(said({ context: 'c'.repeat(MOST_NAME) }, gitlab)).toBeUndefined();
        expect(said({ context: 'c'.repeat(MOST_NAME + 1) }, gitlab)).toBe('too_long');
        for (const url of [
            '',
            'https://',
            'http://',
            'ftp://a',
            'HTTPS://a',
            '//a',
            ' https://a',
        ]) {
            expect(said({ targetUrl: url })).toBe('bad_url');
        }
        expect(said({ targetUrl: 'https://a' })).toBeUndefined();
        expect(said({ targetUrl: 'http://a' })).toBeUndefined();
        for (const [repository, most] of [
            [github, MOST_NAME],
            [gitlab, 255],
            [forgejo, MOST_NAME],
        ] as const) {
            expect(said({ description: 'd'.repeat(most) }, repository)).toBeUndefined();
            expect(said({ description: 'd'.repeat(most + 1) }, repository)).toBe('too_long');
            const url = `https://${'u'.repeat(most - 8)}`;
            expect(said({ targetUrl: url }, repository)).toBeUndefined();
            expect(said({ targetUrl: `${url}u` }, repository)).toBe('too_long');
        }
        // A limit is of bytes: 128 characters of two bytes each are past 255.
        expect(said({ description: 'é'.repeat(127) }, gitlab)).toBeUndefined();
        expect(said({ description: 'é'.repeat(128) }, gitlab)).toBe('too_long');
    });

    test('is read as the forge made it', () => {
        const hub = JSON.stringify({ id: 9, state: 'success', context: 'ci/lint' });
        const set = ran(setStatus(github, 'abc', full), [answer(201, hub)]).found;
        expect([set?.id(), set?.context(), set?.state(), set?.said()]).toEqual([
            9,
            'ci/lint',
            'passed',
            'success',
        ]);
        const lab = JSON.stringify({
            id: 93,
            name: 'default',
            sha: 'abc',
            status: 'running',
            allow_failure: false,
        });
        const job = ran(setStatus(gitlab, 'abc', full), [answer(201, lab)]).found;
        expect([job?.id(), job?.context(), job?.state(), job?.sha()]).toEqual([
            93,
            'default',
            'pending',
            'abc',
        ]);
        // The flow asks for the same request each time it is started.
        const flow = setStatus(github, 'abc', full);
        expect(shown(flow.start())).toEqual(shown(flow.start()));
    });

    test('that is refused is told by its status', () => {
        const refused = (status: number, body: string) =>
            refusal(setStatus(github, 'abc', full), [answer(status, body)]);
        expect(refused(404, '{"message":"Not Found"}')).toEqual(['missing', 404, 'Not Found']);
        expect(refused(404, '')).toEqual(['missing', 404, undefined]);
        expect(refused(403, '{"message":"no"}')).toEqual(['forbidden', 403, 'no']);
        expect(refused(401, '{}')).toEqual(['unauthorized', 401, undefined]);
        expect(refused(422, '{"message":"Validation Failed"}')).toEqual([
            'answered',
            422,
            'Validation Failed',
        ]);
        expect(refused(429, '{}')).toEqual(['rate_limited', 429, undefined]);
        expect(refused(201, '[]')[0]).toBe('malformed');
    });

    test('is sent through a client by its flow', async () => {
        const hub = JSON.stringify({ id: 9, state: 'success', context: 'ci/lint' });
        const set = await setStatus(github, 'abc', full).run(() => answer(201, hub));
        expect(set.id()).toBe(9);
    });
});

describe('a check run made', () => {
    const output: CheckOutput = { title: '2 findings', summary: '## Lint', text: 'more' };
    const made: NewCheckRun = {
        name: 'lint',
        headSha: 'abc',
        progress: { completed: 'failure' },
        output,
        detailsUrl: 'https://ci.example/7',
        externalId: 'run-7',
    };
    const bare: NewCheckRun = { name: 'lint', headSha: 'abc' };

    test('is of the words GitHub has for it', () => {
        expect(CONCLUSIONS).toEqual([
            'success',
            'failure',
            'neutral',
            'cancelled',
            'skipped',
            'timed_out',
            'action_required',
        ]);
        expect(ANNOTATION_LEVELS).toEqual(['notice', 'warning', 'failure']);
        for (const conclusion of CONCLUSIONS) {
            const done = createCheckRun(github, { ...bare, progress: { completed: conclusion } });
            expect(shown(done.start())[2]).toEqual({
                name: 'lint',
                head_sha: 'abc',
                status: 'completed',
                conclusion,
            });
        }
    });

    test('is asked of GitHub with each part it names', () => {
        expect(shown(createCheckRun(github, made).start())).toEqual([
            'POST',
            'https://api.github.com/repos/a/b/check-runs',
            {
                name: 'lint',
                head_sha: 'abc',
                status: 'completed',
                conclusion: 'failure',
                details_url: 'https://ci.example/7',
                external_id: 'run-7',
                output: { title: '2 findings', summary: '## Lint', text: 'more' },
            },
        ]);
        expect(shown(createCheckRun(github, bare).start())[2]).toEqual({
            name: 'lint',
            head_sha: 'abc',
        });
        const running: NewCheckRun = {
            ...bare,
            progress: 'in_progress',
            output: { title: 't', summary: 's' },
        };
        expect(shown(createCheckRun(github, running).start())[2]).toEqual({
            name: 'lint',
            head_sha: 'abc',
            status: 'in_progress',
            output: { title: 't', summary: 's' },
        });
        const queued = createCheckRun(github, { ...bare, progress: 'queued' });
        expect(shown(queued.start())[2]).toEqual({
            name: 'lint',
            head_sha: 'abc',
            status: 'queued',
        });
    });

    test('is read as GitHub made it', () => {
        const run = ran(createCheckRun(github, made), [answer(201)]).found;
        expect([run?.id(), run?.name(), run?.headSha()]).toEqual([7, 'lint', 'abc']);
        expect([run?.state(), run?.said()]).toEqual(['failed', 'failure']);
        expect(run?.url()).toBe('https://github.example/a/b/runs/7');
        expect(run?.detailsUrl()).toBe('https://ci.example/7');
        expect(run?.externalId()).toBeUndefined();
        const waiting = JSON.stringify({
            id: 8,
            name: 'lint',
            head_sha: 'abc',
            status: 'queued',
            conclusion: null,
            details_url: '',
            external_id: 'run-8',
        });
        const queued = ran(createCheckRun(github, made), [answer(201, waiting)]).found;
        expect([queued?.state(), queued?.said()]).toEqual(['pending', 'queued']);
        expect([queued?.url(), queued?.detailsUrl()]).toEqual([undefined, undefined]);
        expect(queued?.externalId()).toBe('run-8');
        expect(refusal(createCheckRun(github, made), [answer(404, '{}')])[0]).toBe('missing');
        expect(refusal(createCheckRun(github, made), [answer(403, '{}')])[0]).toBe('forbidden');
        const past = '{"id":9007199254740992,"name":"a","head_sha":"b","status":"queued"}';
        expect(refusal(createCheckRun(github, made), [answer(201, past)])[0]).toBe('malformed');
        for (const without of ['id', 'name', 'head_sha', 'status']) {
            const held: Record<string, unknown> = JSON.parse(waiting) as Record<string, unknown>;
            const body = JSON.stringify({ ...held, [without]: undefined });
            expect(refusal(createCheckRun(github, made), [answer(201, body)])[0]).toBe('malformed');
        }
    });

    test('that GitHub would refuse is refused before it is sent', () => {
        for (const other of [gitlab, forgejo]) {
            expect(kindOf(() => createCheckRun(other, bare))).toBe('unsupported');
            expect(kindOf(() => updateCheckRun(other, 7, { name: 'lint' }))).toBe('unsupported');
        }
        const said = (run: Partial<NewCheckRun>) =>
            kindOf(() => createCheckRun(github, { ...bare, ...run }));
        expect(said({ headSha: '' })).toBe('bad_name');
        expect(said({ headSha: '..' })).toBe('bad_name');
        expect(said({ name: ' ' })).toBe('empty');
        const longest = 'n'.repeat(MOST_NAME);
        expect(said({ name: longest, externalId: longest })).toBeUndefined();
        expect(said({ name: `${longest}n` })).toBe('too_long');
        expect(said({ externalId: `${longest}n` })).toBe('too_long');
        expect(said({ externalId: '' })).toBeUndefined();
        expect(said({ detailsUrl: 'ci' })).toBe('bad_url');
        const url = `https://${'u'.repeat(MOST_NAME - 8)}`;
        expect(said({ detailsUrl: url })).toBeUndefined();
        expect(said({ detailsUrl: `${url}u` })).toBe('too_long');
        const shows = (held: CheckOutput) => said({ output: held });
        expect(shows({ title: '', summary: 's' })).toBe('empty');
        expect(shows({ title: 't', summary: '\t' })).toBe('empty');
        expect(shows({ title: longest, summary: 's' })).toBeUndefined();
        expect(shows({ title: `${longest}n`, summary: 's' })).toBe('too_long');
        expect([MOST_CHECK_SUMMARY, MOST_CHECK_TEXT]).toEqual([65_535, 65_535]);
        const summary = 's'.repeat(MOST_CHECK_SUMMARY);
        expect(shows({ title: 't', summary })).toBeUndefined();
        expect(shows({ title: 't', summary: `${summary}s` })).toBe('too_long');
        const below = 'x'.repeat(MOST_CHECK_TEXT);
        expect(shows({ title: 't', summary: 's', text: below })).toBeUndefined();
        expect(shows({ title: 't', summary: 's', text: '' })).toBeUndefined();
        expect(shows({ title: 't', summary: 's', text: `${below}x` })).toBe('too_long');
    });
});

/** A change that adds `note` alone to the run 7. */
function noting(note: Annotation): Annotating {
    return updateCheckRun(github, 7, { output: { title: 't', summary: 's' }, annotations: [note] });
}

/** The one annotation the first request of the change that adds `note` carries. */
function noteSent(note: Annotation): unknown {
    const body = shown(noting(note).start())[2] as { output: { annotations: unknown[] } };
    return body.output.annotations[0];
}

describe('an annotation', () => {
    const plain: Annotation = { path: 'src/a.rs', line: 3, level: 'warning', message: 'unused' };

    test('is written as GitHub takes one', () => {
        expect(noteSent(plain)).toEqual({
            path: 'src/a.rs',
            start_line: 3,
            end_line: 3,
            annotation_level: 'warning',
            message: 'unused',
        });
        expect(noteSent({ ...plain, columns: [5, 9], title: 'lint', rawDetails: 'raw' })).toEqual({
            path: 'src/a.rs',
            start_line: 3,
            end_line: 3,
            start_column: 5,
            end_column: 9,
            annotation_level: 'warning',
            message: 'unused',
            title: 'lint',
            raw_details: 'raw',
        });
        expect(
            noteSent({ path: 'a', line: 3, through: 8, level: 'failure', message: 'm' }),
        ).toEqual({
            path: 'a',
            start_line: 3,
            end_line: 8,
            annotation_level: 'failure',
            message: 'm',
        });
        expect(noteSent({ ...plain, title: '', rawDetails: '' })).toEqual({
            path: 'src/a.rs',
            start_line: 3,
            end_line: 3,
            annotation_level: 'warning',
            message: 'unused',
            title: '',
            raw_details: '',
        });
    });

    test('that GitHub would refuse is refused before it is sent', () => {
        const said = (note: Partial<Annotation>) => kindOf(() => noting({ ...plain, ...note }));
        expect(said({ line: 0 })).toBe('bad_name');
        expect(said({ line: 1 })).toBeUndefined();
        expect(said({ line: 1.5 })).toBe('bad_name');
        expect(said({ line: 1.5, through: 3 })).toBe('bad_name');
        expect(said({ through: 2 })).toBe('bad_name');
        expect(said({ through: 3 })).toBeUndefined();
        expect(said({ through: 3.5 })).toBe('bad_name');
        expect(said({ line: 4_294_967_295 })).toBeUndefined();
        expect(said({ through: 4_294_967_296 })).toBe('bad_name');
        expect(said({ through: 4, columns: [1, 2] })).toBe('unsupported');
        expect(said({ columns: [0, 2] })).toBe('bad_name');
        expect(said({ columns: [3, 2] })).toBe('bad_name');
        expect(said({ columns: [1, 1] })).toBeUndefined();
        for (const path of ['', '/a', 'a/', 'a//b', 'a/../b', 'a\0b']) {
            expect(said({ path })).toBe('bad_path');
        }
        expect(said({ path: 'p'.repeat(MOST_FILE_PATH) })).toBeUndefined();
        expect(said({ path: 'p'.repeat(MOST_FILE_PATH + 1) })).toBe('bad_path');
        expect(said({ message: ' ' })).toBe('empty');
        expect(MOST_ANNOTATION_MESSAGE).toBe(64_000);
        expect(said({ message: 'm'.repeat(MOST_ANNOTATION_MESSAGE) })).toBeUndefined();
        expect(said({ message: 'm'.repeat(MOST_ANNOTATION_MESSAGE + 1) })).toBe('too_long');
        expect(MOST_ANNOTATION_TITLE).toBe(255);
        expect(said({ title: 't'.repeat(MOST_ANNOTATION_TITLE) })).toBeUndefined();
        expect(said({ title: 't'.repeat(MOST_ANNOTATION_TITLE + 1) })).toBe('too_long');
        expect(said({ title: 'é'.repeat(128) })).toBe('too_long');
        expect(MOST_ANNOTATION_DETAILS).toBe(64_000);
        expect(said({ rawDetails: 'd'.repeat(MOST_ANNOTATION_DETAILS) })).toBeUndefined();
        expect(said({ rawDetails: 'd'.repeat(MOST_ANNOTATION_DETAILS + 1) })).toBe('too_long');
    });
});

/** A change that concludes a run and adds `count` annotations, each on the line of its place. */
function concluding(count: number): CheckRunEdit {
    const annotations: Annotation[] = [];
    for (let line = 1; line <= count; line += 1) {
        annotations.push({ path: 'a', line, level: 'notice', message: 'm' });
    }
    return {
        progress: { completed: 'success' },
        output: { title: 't', summary: 's', text: 'x' },
        annotations,
    };
}

/** What a request of a change carries, as a test reads it. */
interface Carried {
    readonly status?: string;
    readonly conclusion?: string;
    readonly output?: {
        readonly title: string;
        readonly summary: string;
        readonly text: string;
        readonly annotations?: readonly { readonly start_line: number }[];
    };
}

/** The body of `request`, as a change of a check run writes one. */
function carried(request: HttpRequest): Carried {
    return shown(request)[2] as Carried;
}

/** What a change of 101 annotations fails with over `answers`: its kind and how many were sent. */
function failing(answers: readonly HttpResponse[]): [string, number] {
    const flow = updateCheckRun(github, 7, concluding(101));
    const { failed } = ran(flow, answers);
    if (!(failed instanceof AnnotateError)) {
        throw new Error('it did not fail as a change does');
    }
    expect(flow.sent()).toBe(failed.sent);
    return [failed.kind, failed.sent];
}

describe('a check run changed', () => {
    test('sends its annotations fifty to a request, in their order', () => {
        expect(MOST_ANNOTATIONS).toBe(50);
        const cases: readonly (readonly [number, readonly number[]])[] = [
            [0, [0]],
            [1, [1]],
            [50, [50]],
            [51, [50, 1]],
            [100, [50, 50]],
            [101, [50, 50, 1]],
        ];
        for (const [count, sizes] of cases) {
            const flow = updateCheckRun(github, 7, concluding(count));
            const { sent, found } = ran(
                flow,
                sizes.map(() => answer(200)),
            );
            expect(found?.id()).toBe(7);
            expect(sent.map((request) => shown(request).slice(0, 2))).toEqual(
                sizes.map(() => ['PATCH', 'https://api.github.com/repos/a/b/check-runs/7']),
            );
            const bodies = sent.map(carried);
            // Every request carries the output; the last alone concludes.
            for (const body of bodies) {
                expect([body.output?.title, body.output?.summary, body.output?.text]).toEqual([
                    't',
                    's',
                    'x',
                ]);
            }
            expect(bodies.map((body) => body.conclusion)).toEqual(
                sizes.map((_, at) => (at === sizes.length - 1 ? 'success' : undefined)),
            );
            expect(bodies.map((body) => body.status)).toEqual(
                sizes.map((_, at) => (at === sizes.length - 1 ? 'completed' : undefined)),
            );
            expect(bodies.map((body) => body.output?.annotations?.length ?? 0)).toEqual(sizes);
            const lines = bodies.flatMap((body) =>
                (body.output?.annotations ?? []).map((note) => note.start_line),
            );
            expect(lines).toEqual(concluding(count).annotations?.map((note) => note.line));
            expect(flow.sent()).toBe(count);
        }
        // A change of no annotation names no list of them.
        const none = carried(updateCheckRun(github, 7, concluding(0)).start());
        expect(none.output).toEqual({ title: 't', summary: 's', text: 'x' });
    });

    test('names something, and an output for its annotations', () => {
        const said = (edit: CheckRunEdit, id = 7) => kindOf(() => updateCheckRun(github, id, edit));
        const note: Annotation = { path: 'a', line: 1, level: 'notice', message: 'm' };
        expect(said({})).toBe('empty');
        expect(said({ name: 'lint', annotations: [note] })).toBe('empty');
        expect(said({ annotations: [note] })).toBe('empty');
        expect(said({ annotations: [] })).toBe('empty');
        expect(said({ name: '' })).toBe('empty');
        expect(said({ name: 'lint' }, MOST_NUMBER + 1)).toBe('bad_name');
        expect(said({ name: 'lint' }, -1)).toBe('bad_name');
        expect(said({ name: 'lint' }, MOST_NUMBER)).toBeUndefined();
        const named = updateCheckRun(github, 7, {
            name: 'lint',
            progress: 'queued',
            detailsUrl: 'https://ci.example/7',
            externalId: 'run-7',
        });
        expect(shown(named.start())[2]).toEqual({
            name: 'lint',
            status: 'queued',
            details_url: 'https://ci.example/7',
            external_id: 'run-7',
        });
        const alone = updateCheckRun(github, 7, { output: { title: 't', summary: 's' } });
        expect(shown(alone.start())[2]).toEqual({ output: { title: 't', summary: 's' } });
    });

    test('that fails part way counts the annotations sent', () => {
        expect(failing([answer(422, '{}')])).toEqual(['answered', 0]);
        expect(failing([answer(200), answer(404, '{}')])).toEqual(['missing', 50]);
        expect(failing([answer(200), answer(200), answer(403, '{}')])).toEqual(['forbidden', 100]);
        expect(failing([answer(200), answer(429, '{}')])).toEqual(['rate_limited', 50]);
        // An answer too long to keep is a success all the same: GitHub took its annotations.
        expect(failing([answer(200, null)])).toEqual(['too_long', 50]);
        // An answer of another status that is too long to keep took none.
        expect(failing([answer(301, null)])[1]).toBe(0);
        expect(failing([answer(199, null)])[1]).toBe(0);
        expect(failing([answer(299, null)])[1]).toBe(50);
        expect(failing([answer(300, null)])[1]).toBe(0);
        // The last answer was a success, so every annotation was taken.
        expect(failing([answer(200), answer(200), answer(200, '{')])).toEqual(['malformed', 101]);
        // An answer before the last is taken for a success by its status alone.
        const flow = updateCheckRun(github, 7, concluding(51));
        expect(ran(flow, [answer(200, '{'), answer(200)]).found?.id()).toBe(7);
    });

    test('says why it failed, in the words of the refusal', () => {
        const flow = updateCheckRun(github, 7, concluding(51));
        const { failed } = ran(flow, [answer(200), answer(403, '{"message":"no"}')]);
        const refused = failed as AnnotateError;
        expect(refused.name).toBe('AnnotateError');
        expect(refused.cause).toBeInstanceOf(ForgeError);
        const cause = refused.cause as ForgeError;
        expect([cause.kind, cause.status, cause.answered]).toEqual(['forbidden', 403, 'no']);
        expect(refused.message).toBe(`${cause.message}, after 50 annotations were sent`);
        // The refusal's own message is within this one, and the forge's words in neither.
        const { given } = refused.said;
        expect(refused.said.id).toBe('forge.annotated.refused');
        expect(JSON.stringify(refused.said)).toContain(JSON.stringify(cause.said));
        expect(given).toHaveLength(2);
        // What a caller's own client threw is no refusal of the forge's.
        const hung = new Error('hung up');
        const unanswered = new AnnotateError(hung, 2);
        expect([unanswered.kind, unanswered.sent, unanswered.cause]).toEqual([
            'unanswered',
            2,
            hung,
        ]);
        expect(unanswered.message).toBe('nothing answered, after 2 annotations were sent');
        expect(JSON.stringify(unanswered.said)).toContain('"forge.reason.unanswered"');
    });

    test('begins again where it is started again, and runs through a client', async () => {
        const flow = updateCheckRun(github, 7, concluding(101));
        const begun = shown(flow.start());
        expect(flow.sent()).toBe(0);
        expect(flow.answer(answer(200)).act).toBe('send');
        expect(flow.sent()).toBe(50);
        expect(shown(flow.start())).toEqual(begun);
        expect(flow.sent()).toBe(0);
        const asked: number[] = [];
        const run = await flow.run((request) => {
            asked.push(carried(request).output?.annotations?.length ?? 0);
            return answer(200);
        });
        expect(run.id()).toBe(7);
        expect(asked).toEqual([50, 50, 1]);
    });
});
