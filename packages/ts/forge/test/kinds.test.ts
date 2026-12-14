// What each forge writes past what the vectors show: a state or a tool it names that is none of
// those known, an item that leaves out what it may, and each flow run with any client.
import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { expect, test } from 'vitest';

import { Api, Variable } from '../src/index.ts';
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
    const body = JSON.stringify([{ iid: 3, title: '1.0', state: 'closed' }]);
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
