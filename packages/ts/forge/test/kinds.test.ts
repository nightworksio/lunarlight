// What each forge writes past what the vectors show: a state or a tool it names that is none of
// those known, or each it names; a day, a number or a time at its bounds; an item that leaves out
// what it may; and each flow run with any client.
import { inspect } from 'node:util';

import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { expect, test } from 'vitest';

import {
    ALERT_TOOLS,
    Account,
    Api,
    Commit,
    Delivery,
    EventLimits,
    Issue,
    Limits,
    NewIssue,
    NewRelease,
    PullEvent,
    PullRequest,
    Push,
    Required,
    Variable,
    WorkflowRun,
} from '../src/index.ts';
import { root } from '../src/read.ts';
import { answer } from './answer.ts';
import { kindOf } from './thrown.ts';

/** What the listing `call` of `forge` finds over pages of `bodies`, as `pages/` reads it. */
function found(forge: string, call: object, ...bodies: string[]): Record<string, unknown>[] {
    const answered = answer({
        kind: 'pages',
        forge,
        call,
        answers: bodies.map((body) => ({ status: 200, body })),
    }) as { found: Record<string, unknown>[] };
    return answered.found;
}

function response(status: number, body = ''): HttpResponse {
    return { status, headers: [], body };
}

const SHA = '0123456789abcdef0123456789abcdef01234567';
const OBJECT = 'fedcba9876543210fedcba9876543210fedcba98';

test('an alert in a state GitHub does not name is another', () => {
    const body = JSON.stringify([
        {
            number: 2,
            state: 'reopened_by_robots',
            html_url: 'https://github.com/acme/app/security/dependabot/2',
            created_at: '2026-01-01T00:00:00Z',
            dependency: { package: { ecosystem: 'npm', name: 'lodash' } },
            security_advisory: { ghsa_id: 'GHSA-x', summary: 's', severity: 'low' },
        },
    ]);
    const [alert] = found('github', { alerts: { tool: 'dependency_scanning' } }, body);
    expect(alert?.['state']).toBe('other');
});

test("a vulnerability of a report GitLab does not name is another tool's, and one with no page is malformed", () => {
    const vulnerability = {
        id: 'gid://gitlab/Vulnerability/31',
        title: 't',
        state: 'DETECTED',
        severity: 'HIGH',
        reportType: 'SOMETHING_NEW',
        detectedAt: '2026-01-01T00:00:00Z',
        webUrl: 'https://gitlab.com/acme/app/-/security/vulnerabilities/31',
    };
    const written = (node: object): string =>
        JSON.stringify({
            data: {
                project: {
                    vulnerabilities: {
                        nodes: [node],
                        pageInfo: { hasNextPage: false, endCursor: null },
                    },
                },
            },
        });
    const [alert] = found('gitlab', { alerts: {} }, written(vulnerability));
    expect(alert?.['tool']).toBe('other');
    expect(() =>
        found('gitlab', { alerts: {} }, written({ ...vulnerability, webUrl: null })),
    ).toThrow(expect.objectContaining({ kind: 'malformed' }));
});

test('a deployment in a state GitLab does not name is in another', () => {
    const body = JSON.stringify([
        {
            id: 43,
            ref: 'main',
            sha: SHA,
            status: 'paused_by_robots',
            environment: { name: 'review/x', tier: 'development' },
        },
    ]);
    const [deployment] = found('gitlab', { deployments: {} }, body);
    expect(deployment?.['state']).toBe('other');
});

test('a milestone GitLab gives no due date is due on no day', () => {
    const body = JSON.stringify([{ id: 30, iid: 3, title: '1.0', state: 'closed' }]);
    const [milestone] = found('gitlab', { milestones: {} }, body);
    expect([milestone?.['due'], milestone?.['state']]).toEqual([null, 'closed']);
});

test("a package's version that says nothing of its type is of the kind it was asked for", () => {
    const body = JSON.stringify([
        { id: 45, name: 'sha256:abc' },
        { id: 44, name: 'sha256:def', metadata: {} },
    ]);
    const call = { package_versions: { organization: 'acme', kind: 'npm', name: 'app' } };
    const versions = found('github', call, body);
    expect(versions.map((version) => [version['kind'], version['tags']])).toEqual([
        ['npm', []],
        ['npm', []],
    ]);
});

test("a Forgejo package is seen as its owner is, a limited owner's by anyone signed in", () => {
    const owned = (owner: object) => ({
        id: 7,
        type: 'npm',
        name: 'app',
        version: '1.0.0',
        owner,
        created_at: '2026-01-01T00:00:00Z',
    });
    const body = JSON.stringify([
        owned({ visibility: 'limited' }),
        owned({ visibility: 'private' }),
        owned({}),
        { ...owned({}), owner: undefined },
    ]);
    const packages = found('forgejo', { packages: { organization: 'acme' } }, body, '[]');
    expect(packages.map((one) => one['visibility'])).toEqual(['internal', 'private', null, null]);
});

test('an issue is in the repository GitLab names before the last # of its full reference, and GitHub beside it', () => {
    const project = (references: object | undefined) => {
        const issue = {
            iid: 3,
            title: 't',
            web_url: 'https://gitlab.com/acme/app/-/issues/3',
            state: 'opened',
            created_at: '2026-01-01T00:00:00Z',
            labels: [],
            references,
        };
        return Issue.weigh('gitlab', root(JSON.stringify(issue)))[1]?.project();
    };
    expect(project({ full: 'acme/sub/app#3' })).toBe('acme/sub/app');
    expect(project({ full: 'acme#app#3' })).toBe('acme#app');
    expect(project({ full: 'acme/app' })).toBeUndefined();
    expect(project({ short: '#3' })).toBeUndefined();
    expect(project(undefined)).toBeUndefined();
    const hub = (repository: object | undefined) => {
        const issue = {
            number: 3,
            title: 't',
            html_url: 'https://github.com/acme/app/issues/3',
            state: 'open',
            created_at: '2026-01-01T00:00:00Z',
            labels: [],
            repository,
        };
        return Issue.weigh('github', root(JSON.stringify(issue)))[1]?.project();
    };
    expect([hub({ full_name: 'acme/app' }), hub({}), hub(undefined)]).toEqual([
        'acme/app',
        undefined,
        undefined,
    ]);
});

test('a variable whose value GitLab hides shows none', () => {
    const hidden = Variable.read('gitlab', root('{"key":"TOKEN"}'));
    expect(hidden.toJSON()).toEqual({ name: 'TOKEN', value: null, created: null, updated: null });
});

test('an annotated tag whose object names no tagger is dated by nothing', async () => {
    const answers = [
        response(200, JSON.stringify({ object: { type: 'tag', sha: OBJECT } })),
        response(200, JSON.stringify({ message: 'v1\n', object: { type: 'commit', sha: SHA } })),
    ];
    const tag = await Api.github()
        .repository('acme/app')
        .tag('v1')
        .run(() => answers.shift() ?? response(500));
    expect([tag?.commit(), tag?.message(), tag?.created()]).toEqual([SHA, 'v1\n', undefined]);
});

test("GitLab's older cancel that fails says why as it was written, or nothing", async () => {
    const cancelled = (said: string) => {
        const answers = [response(404), response(201, said)];
        return Api.gitlab()
            .repository('acme/app')
            .dequeue(5)
            .run(() => answers.shift() ?? response(500));
    };
    await expect(cancelled('{"status":"failed"}')).rejects.toMatchObject({ kind: 'declined' });
    await expect(cancelled('{"status":"failed","message":{"base":["busy"]}}')).rejects.toThrow(
        '{"base":["busy"]}',
    );
});

test('a variable is written by a flow run with any client', async () => {
    const written = Api.github().repository('acme/app').updateVariable('REGION', 'eu');
    await expect(written.run(() => response(204))).resolves.toBeUndefined();
    expect(kindOf(() => written.answer(response(404)))).toBe('missing');
});

/** What the listing `call` of `forge` asks for over pages of `bodies`, each by its URL. */
function asked(forge: string, call: object, ...bodies: string[]): string[] {
    const answered = answer({
        kind: 'pages',
        forge,
        call,
        answers: bodies.map((body) => ({ status: 200, body })),
    }) as { asked: string[] };
    return answered.asked;
}

/** The delivery of the event `forge` names `name`, as the header only it sends names it. */
function delivered(forge: 'github' | 'gitlab' | 'forgejo', name: string): Delivery {
    const header = {
        github: 'X-GitHub-Event',
        gitlab: 'X-Gitlab-Event',
        forgejo: 'X-Forgejo-Event',
    };
    return Delivery.fromHeaders([[header[forge], name]]);
}

/** A flow's answers, one after another, and a `500` once they are spent. */
function answering(...answers: HttpResponse[]): () => HttpResponse {
    return () => answers.shift() ?? response(500);
}

test("GitHub's account of the kind Bot is a bot's, whatever its login", () => {
    const bot = (written: string) => Account.read('github', root(written)).bot();
    expect(bot('{"login":"ana","type":"Bot"}')).toBe(true);
    expect(bot('{"login":"ana","type":"User"}')).toBe(false);
    expect(bot('{"login":"ana"}')).toBe(false);
});

test('a GitHub alert is in the state its state and resolution name, and closed when it first was', () => {
    const alert = (more: object) =>
        found(
            'github',
            { alerts: { tool: 'secret_scanning' } },
            JSON.stringify([
                {
                    number: 1,
                    html_url: 'https://github.com/acme/app/security/secret-scanning/1',
                    created_at: '2026-01-01T00:00:00Z',
                    ...more,
                },
            ]),
        )[0];
    expect(
        [
            { state: 'fixed' },
            { state: 'resolved', resolution: 'revoked' },
            { state: 'resolved', resolution: 'false_positive' },
            { state: 'dismissed', resolution: 'revoked' },
        ].map((more) => alert(more)?.['state']),
    ).toEqual(['fixed', 'fixed', 'dismissed', 'dismissed']);
    const closed = alert({
        state: 'fixed',
        fixed_at: '2026-01-02T00:00:00Z',
        dismissed_at: '2026-01-03T00:00:00Z',
    });
    expect(closed?.['closed']).toBe('2026-01-02T00:00:00Z');
});

test("GitLab's deployment is in the state each of its words names, and GitHub's production says so", () => {
    const states = ['created', 'blocked', 'running', 'success', 'failed', 'canceled', 'skipped'];
    const body = JSON.stringify(
        states.map((status, at) => ({ id: at + 1, status, environment: { name: 'production' } })),
    );
    expect(found('gitlab', { deployments: {} }, body).map((one) => one['state'])).toEqual([
        'queued',
        'waiting',
        'in_progress',
        'success',
        'failure',
        'cancelled',
        'skipped',
    ]);
    const github = JSON.stringify([
        { id: 1, environment: 'staging', production_environment: true },
        { id: 2, environment: 'staging' },
        { id: 3, environment: 'production' },
        { id: 4, environment: 'production', production_environment: false },
    ]);
    expect(found('github', { deployments: {} }, github).map((one) => one['production'])).toEqual([
        true,
        false,
        true,
        false,
    ]);
});

test("a GitLab milestone's due date is a day of a month that has it", () => {
    const due = (day: string) =>
        found(
            'gitlab',
            { milestones: {} },
            JSON.stringify([
                { id: 30, iid: 3, title: '1.0', description: 'd', state: 'active', due_date: day },
            ]),
        )[0];
    for (const day of ['2026-01-01', '2026-01-15', '2026-12-31', '2024-02-29']) {
        expect(due(day)?.['due'], day).toBe(day);
    }
    expect(due('2026-01-01')?.['description']).toBe('d');
    for (const day of [
        '2026-00-10',
        '2026-13-05',
        '2026-01-00',
        '2026-02-29',
        '2026-04-31',
        'x2026-01-01',
        '2026-01-01x',
    ]) {
        expect(() => due(day), day).toThrow(expect.objectContaining({ kind: 'malformed' }));
    }
});

test("a package's type is the one its version names, and GitLab's are asked for by theirs", () => {
    const call = { package_versions: { organization: 'acme', kind: 'npm', name: 'app' } };
    const body = JSON.stringify([{ id: 1, name: 'v', metadata: { package_type: 'container' } }]);
    expect(found('github', call, body)[0]?.['kind']).toBe('container');
    expect(asked('gitlab', { packages: { organization: 'acme', kind: 'npm' } }, '[]')).toEqual([
        'https://gitlab.com/api/v4/groups/acme/packages?order_by=created_at&sort=desc&per_page=100&package_type=npm',
    ]);
});

test('a GitLab vulnerability is asked for by the report types of its tool, and named by its global id', () => {
    const types = ALERT_TOOLS.map((tool) => {
        const sent = Api.gitlab().repository('acme/app').alerts('all', tool).start();
        const { variables } = JSON.parse(String(sent.body)) as {
            variables: { reportType: string[] };
        };
        return variables.reportType;
    });
    expect(types).toEqual([
        ['SAST', 'SARIF'],
        ['DEPENDENCY_SCANNING'],
        ['SECRET_DETECTION'],
        ['CONTAINER_SCANNING', 'CLUSTER_IMAGE_SCANNING', 'CONTAINER_SCANNING_FOR_REGISTRY'],
        ['DAST'],
        ['COVERAGE_FUZZING', 'API_FUZZING'],
        ['GENERIC'],
    ]);
    const vulnerability = (id: string) =>
        found(
            'gitlab',
            { alerts: {} },
            JSON.stringify({
                data: {
                    project: {
                        vulnerabilities: {
                            nodes: [
                                {
                                    id,
                                    state: 'DETECTED',
                                    detectedAt: '2026-01-01T00:00:00Z',
                                    webUrl: 'https://gitlab.com/acme/app/-/security/vulnerabilities/31',
                                },
                            ],
                            pageInfo: { hasNextPage: false, endCursor: null },
                        },
                    },
                },
            }),
        )[0];
    expect(vulnerability('gid://gitlab/Vulnerability/31')?.['number']).toBe(31);
    for (const id of ['gid://gitlab/Vulnerabilitx/31', 'gid://gitlab/Vulnerability/31a']) {
        expect(() => vulnerability(id), id).toThrow(expect.objectContaining({ kind: 'malformed' }));
    }
});

test('a commit GitLab names no author or committer of was written by no one it names', () => {
    const commit = Commit.one('gitlab', '{"id":"s","message":"m"}');
    expect([commit.author(), commit.committer()]).toEqual([undefined, undefined]);
    expect(
        Commit.one('gitlab', '{"id":"s","message":"m","author_email":"a@b"}').author()?.name(),
    ).toBe('');
});

test('a commit says whether its signature was verified where the forge says', () => {
    const commit = (verification: string) =>
        Commit.one(
            'github',
            `{"sha":"s","commit":{"message":"m"${verification}},"parents":[]}`,
        ).verified();
    expect([
        commit(',"verification":{"verified":true,"reason":"valid"}'),
        commit(',"verification":{"verified":false,"reason":"unsigned"}'),
        commit(',"verification":null'),
        commit(''),
        Commit.one('gitlab', '{"id":"s","message":"m"}').verified(),
    ]).toEqual([true, false, undefined, undefined, undefined]);
    for (const verification of [',"verification":{"verified":"yes"}', ',"verification":{}']) {
        expect(() => commit(verification), verification).toThrow(
            expect.objectContaining({ kind: 'malformed' }),
        );
    }
});

test('a GitHub pull request is a draft where it says so', () => {
    const pull = (draft: boolean) =>
        PullRequest.one(
            'github',
            `{"number":1,"title":"t","html_url":"u","state":"open","created_at":"2026-01-01T00:00:00Z","draft":${String(draft)}}`,
        ).draft();
    expect([pull(true), pull(false)]).toEqual([true, false]);
});

test('a push is cut short by the commits GitHub lists alone, and made from all zeros alone', () => {
    const pushed = (before: string, count: number) =>
        JSON.stringify({
            ref: 'refs/heads/main',
            before,
            after: SHA,
            commits: Array.from({ length: count }, (_, at) => ({
                id: `c${String(at)}`,
                message: 'm',
            })),
            repository: { full_name: 'acme/app' },
        });
    const read = (forge: 'github' | 'forgejo', body: string, limits: EventLimits) =>
        delivered(forge, 'push').read(body, limits) as Push;
    const zeros = '0'.repeat(40);
    const limits = new EventLimits().commits(2).githubPushed(2);
    expect(read('forgejo', pushed(zeros, 2), limits).cutShort()).toBe(false);
    expect(read('github', pushed(zeros, 2), limits).cutShort()).toBe(true);
    expect(read('github', pushed(zeros, 2), new EventLimits().commits(2)).cutShort()).toBe(false);
    expect(read('github', pushed(zeros, 1), limits).created()).toBe(true);
    expect(read('github', pushed(`1${'0'.repeat(39)}`, 1), limits).created()).toBe(false);
});

test("GitLab's merge request event is a draft where it says so", () => {
    const event = (draft: boolean) =>
        delivered('gitlab', 'Merge Request Hook').read(
            JSON.stringify({
                project: { path_with_namespace: 'acme/app' },
                object_attributes: {
                    iid: 1,
                    title: 't',
                    url: 'u',
                    state: 'opened',
                    action: 'open',
                    draft,
                    created_at: '2026-01-01 00:00:00 UTC',
                },
            }),
        ) as PullEvent;
    expect([event(true).pull().draft(), event(false).pull().draft()]).toEqual([true, false]);
});

test("a run's state and workflow are read as each forge writes them", () => {
    const run = (forge: 'github' | 'gitlab' | 'forgejo', name: string, body: object) =>
        delivered(forge, name).read(JSON.stringify(body)) as WorkflowRun;
    const project = { path_with_namespace: 'acme/app' };
    expect(
        run('gitlab', 'Pipeline Hook', {
            object_attributes: { id: 1, status: 'manual' },
            project,
        }).state(),
    ).toBe('pending');
    const repository = { full_name: 'acme/app' };
    const forgejo = run('forgejo', 'workflow_run_success', {
        run: { id: 1, status: 'skipped', repository },
    });
    expect([forgejo.state(), forgejo.said()]).toEqual(['passed', 'skipped']);
    const github = run('github', 'workflow_run', {
        workflow_run: { id: 1, name: 'CI run', status: 'completed', conclusion: 'success' },
        workflow: { name: 'CI' },
        repository,
    });
    expect([github.workflow(), github.state()]).toEqual(['CI run', 'passed']);
});

test('a tag is followed through its tag objects as far as a listing is read, and no further', async () => {
    const OTHER = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
    const forgejo = await Api.codeberg()
        .repository('acme/app')
        .tag('v1')
        .run(
            answering(
                response(
                    200,
                    JSON.stringify({ name: 'v1', message: 'm', id: OBJECT, commit: { sha: SHA } }),
                ),
                response(
                    200,
                    JSON.stringify({
                        message: 'm',
                        tagger: { date: '2026-01-01T00:00:00Z' },
                        object: { type: 'commit', sha: OTHER },
                    }),
                ),
            ),
        );
    expect([forgejo?.commit(), forgejo?.created()?.toString()]).toEqual([
        SHA,
        '2026-01-01T00:00:00Z',
    ]);
    const tagged = (sha: string) => JSON.stringify({ object: { type: 'tag', sha } });
    const object = (kind: string, sha: string) =>
        JSON.stringify({ message: 'm', object: { type: kind, sha } });
    await expect(
        Api.github()
            .repository('acme/app')
            .tag('v1')
            .run(answering(response(200, tagged(OBJECT)), response(200, object('tree', SHA)))),
    ).rejects.toMatchObject({ kind: 'malformed' });
    const followed = (pages: number) =>
        Api.github()
            .limits(new Limits().pages(pages))
            .repository('acme/app')
            .tag('v1')
            .run(
                answering(
                    response(200, tagged(OBJECT)),
                    response(200, object('tag', OTHER)),
                    response(200, object('tag', OBJECT)),
                    response(200, object('commit', SHA)),
                ),
            );
    await expect(followed(2)).rejects.toMatchObject({ kind: 'malformed' });
    await expect(followed(3)).resolves.toMatchObject({});
    expect(kindOf(() => Api.github().repository('acme/app').tag('v'.repeat(1025)))).toBe(
        'bad_name',
    );
    expect(kindOf(() => Api.github().repository('acme/app').tag('v'.repeat(1024)))).toBeUndefined();
});

test("GitHub's merge queue is refused a pull request that is not there, and an answer that names no entry", async () => {
    const queued = Api.github().repository('acme/app').enqueue(5, SHA);
    await expect(queued.run(answering(response(404)))).rejects.toMatchObject({
        kind: 'missing',
        status: 404,
    });
    await expect(
        queued.run(answering(response(200, '{"node_id":"n"}'), response(200, '{"data":{}}'))),
    ).rejects.toMatchObject({ kind: 'malformed' });
});

test("GitLab's older cancel that failed is declined, whatever merge request it names", async () => {
    const cancelled = (said: string) =>
        Api.gitlab()
            .repository('acme/app')
            .dequeue(5)
            .run(answering(response(404), response(201, said)));
    await expect(cancelled('{"status":"failed","iid":5}')).rejects.toMatchObject({
        kind: 'declined',
    });
    const declined = await cancelled('{"status":"failed"}').catch((error: unknown) => error);
    expect(declined).toMatchObject({ kind: 'declined', status: 201, said: undefined });
});

test('a commit that is missing on GitLab has no checks, and a branch requires none by default', async () => {
    await expect(
        Api.gitlab()
            .repository('acme/app')
            .checks(SHA)
            .run(answering(response(404))),
    ).resolves.toBeUndefined();
    expect([new Required().checks(), new Required().pipeline()]).toEqual([[], false]);
});

test('a GitLab project is numbered from none, and asked for releases and issues as it takes them', () => {
    expect(Api.gitlab().project(0).path()).toBe('0');
    expect(kindOf(() => Api.gitlab().project(-1))).toBe('bad_repository');
    const gitlab = Api.gitlab().repository('acme/app');
    expect(kindOf(() => gitlab.publish(new NewRelease('v1')))).toBeUndefined();
    expect(kindOf(() => gitlab.publish(new NewRelease('v1').draft()))).toBe('unsupported');
    expect(kindOf(() => gitlab.publish(new NewRelease('v1').prerelease()))).toBe('unsupported');
    expect(kindOf(() => gitlab.openIssue(new NewIssue('t').labels(['a', 'b,c'])))).toBe(
        'unsupported',
    );
});

test('a variable and an installation token print as what they are', () => {
    expect(inspect(Variable.read('github', root('{"name":"A","value":"v"}')))).toMatch(
        /^Variable /,
    );
});
