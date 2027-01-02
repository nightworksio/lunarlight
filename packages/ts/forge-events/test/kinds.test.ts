// What each forge writes in a delivery past what the vectors show: a push cut short or made, a
// merge request a draft, a run's state, and a time as GitLab writes most of them.
import { expect, test } from 'vitest';

import { kindOf } from '../../forge/test/thrown.ts';
import { hookAt, hookAtAny, latest } from '../src/delivered.ts';
import {
    Delivery,
    EventLimits,
    type PullEvent,
    type Push,
    type WorkflowRun,
} from '../src/index.ts';
import { quick } from '../../tools/quick.ts';

const SHA = '0123456789abcdef0123456789abcdef01234567';

/** The delivery of the event `forge` names `name`, as the header only it sends names it. */
function delivered(forge: 'github' | 'gitlab' | 'forgejo', name: string): Delivery {
    const header = {
        github: 'X-GitHub-Event',
        gitlab: 'X-Gitlab-Event',
        forgejo: 'X-Forgejo-Event',
    };
    return Delivery.fromHeaders([[header[forge], name]]);
}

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

test('a time is read from a webhook as RFC 3339 writes one, or as GitLab writes most', () => {
    expect(hookAt('2026-10-28 21:42:40 UTC').toString()).toBe('2026-10-28T21:42:40Z');
    expect(hookAt('2011-12-12T14:27:31+02:00').toString()).toBe('2011-12-12T12:27:31Z');
    for (const written of [
        '2026-10-28T21:42:40Z UTC',
        '2026-10-28 21:42:40 +02:00 UTC',
        ' UTC',
        'x 2026-10-28 21:42:40 UTC',
        '2026-10-28 21:42:40 UTCx',
        '2026-10-28 21:42:40 UTC ',
        '2026-10-28\t21:42:40 UTC',
    ]) {
        expect(
            kindOf(() => hookAt(written)),
            written,
        ).toBe('malformed');
    }
    expect(hookAtAny(undefined)).toBeUndefined();
    expect(hookAtAny('2026-01-01 00:00:00 UTC')?.toString()).toBe('2026-01-01T00:00:00Z');
});

test('each event names its repository as the delivery describes it', () => {
    const hub = { id: 7, full_name: 'acme/app', private: false };
    const lab = { id: 9, name: 'My App', path_with_namespace: 'group/app' };
    const person = { login: 'octo' };
    const pull = {
        number: 1,
        title: 't',
        state: 'open',
        html_url: 'u',
        created_at: '2026-01-01T00:00:00Z',
        user: person,
        base: { ref: 'main' },
        head: { ref: 'x', sha: SHA },
    };
    const issue = {
        number: 1,
        title: 't',
        state: 'open',
        html_url: 'u',
        created_at: '2026-01-01T00:00:00Z',
        user: person,
        labels: [],
    };
    const push = { ref: 'refs/heads/main', before: SHA, after: SHA };
    const release = { tag_name: 'v1', html_url: 'u' };
    const cases: [string, object][] = [
        ['push', push],
        ['release', { action: 'published', release }],
        ['pull_request', { action: 'opened', pull_request: pull }],
        ['workflow_run', { workflow_run: { id: 3, status: 'queued' } }],
        ['issues', { action: 'opened', issue }],
    ];
    const read = (forge: 'github' | 'gitlab' | 'forgejo', name: string, body: object) =>
        delivered(forge, name).read(JSON.stringify(body)) as Push;
    for (const [name, body] of cases) {
        const event = read('github', name, { ...body, repository: hub });
        expect([event.repository(), event.source().id, event.source().visibility]).toEqual([
            'acme/app',
            7,
            'public',
        ]);
    }
    const attributes = { iid: 1, title: 't', url: 'u', created_at: '2026-01-01T00:00:00Z' };
    const theirs: [string, object][] = [
        ['Push Hook', push],
        ['Release Hook', { action: 'create', tag: 'v1', url: 'u' }],
        ['Merge Request Hook', { object_attributes: { ...attributes, state: 'opened' } }],
        ['Pipeline Hook', { object_attributes: { id: 3, status: 'success' } }],
        ['Issue Hook', { object_attributes: { ...attributes, state: 'opened' } }],
    ];
    for (const [name, body] of theirs) {
        const event = read('gitlab', name, { ...body, project: lab });
        expect([event.repository(), event.source().title, event.source().id]).toEqual([
            'group/app',
            'My App',
            9,
        ]);
    }
    const run = { id: 3, status: 'success', repository: { ...hub, internal: true } };
    const ran = read('forgejo', 'workflow_run_success', { run });
    expect(ran.source().visibility).toBe('internal');
});

test('a pull request action is read of the forge that says it so alone', () => {
    const action = (forge: 'github' | 'forgejo', said: string): string =>
        (
            delivered(forge, 'pull_request').read(
                JSON.stringify({
                    action: said,
                    pull_request: {
                        number: 7,
                        title: 't',
                        html_url: 'u',
                        state: 'open',
                        created_at: '2026-01-01T00:00:00Z',
                    },
                    repository: { full_name: 'acme/app' },
                }),
            ) as PullEvent
        ).action();
    const cases = [
        ['synchronize', 'pushed', 'other'],
        ['synchronized', 'other', 'pushed'],
        ['ready_for_review', 'ready', 'other'],
        ['converted_to_draft', 'drafted', 'other'],
        ['reopened', 'reopened', 'reopened'],
    ];
    for (const [said, github, forgejo] of cases as [string, string, string][]) {
        expect([action('github', said), action('forgejo', said)]).toEqual([github, forgejo]);
    }
});

test('a time a forge has none of is no time, and one with an offset of no colon is read', () => {
    const none = '0001-01-01T00:00:00Z';
    const first = '1970-01-01T00:00:00Z';
    expect(latest(undefined, none, first, '2026-01-01 00:00:00 UTC')?.toString()).toBe(
        '2026-01-01T00:00:00Z',
    );
    expect(latest(undefined, none, first)).toBeUndefined();
    expect(hookAt('2021-04-28 21:50:00 +0200').toString()).toBe('2021-04-28T19:50:00Z');
    for (const written of [
        '2026-10-28 21:42:40 +02:00',
        '2026-10-28 21:42:40 +020',
        '2026-10-28 21:42:40 0200',
        '2026-10-28 +0200',
        '2026-10-28 21:42:40 +0200[Europe/Paris]',
    ]) {
        expect(kindOf(() => hookAt(written))).toBe('malformed');
    }
});

test("a pull request's event names the accounts it asks to review", () => {
    const read = delivered('github', 'pull_request').read(
        JSON.stringify({
            action: 'review_requested',
            pull_request: {
                number: 7,
                title: 't',
                html_url: 'u',
                state: 'open',
                created_at: '2026-01-01T00:00:00Z',
                requested_reviewers: [{ login: 'ana', id: 11 }],
            },
            repository: { full_name: 'acme/app' },
        }),
    ) as PullEvent;
    expect(read.reviewers()?.map((account) => account.login())).toEqual(['ana']);
});

test('a time of millions of characters is refused as any that is none', () => {
    const time = '\u4e00'.repeat(quick(10_000_000, 100_000));
    for (const written of [` ${time} UTC`, ` ${time} +0200`]) {
        expect(kindOf(() => hookAt(written))).toBe('malformed');
    }
});
