import { describe, expect, test } from 'vitest';

import { KINDS } from '@nightworksio/lunarlight-forge';

import { kindOf, refused } from '../../forge/test/thrown.ts';
import {
    Delivery,
    EVENT_KINDS,
    EventLimits,
    GITHUB_PUSHED,
    MOST_EVENT_BYTES,
    MOST_PUSHED,
    PULL_ACTIONS,
    Push,
    RELEASE_ACTIONS,
} from '../src/index.ts';

const SHA = '0123456789abcdef0123456789abcdef01234567';

/** A GitHub push of `count` commits, each adding a file of its own, as its body's text. */
function pushed(count: number): string {
    const commits = Array.from({ length: count }, (_, at) => ({
        id: `c${String(at)}`,
        message: 'm',
        added: [`f${String(at)}`],
    }));
    return JSON.stringify({
        ref: 'refs/heads/main',
        before: SHA,
        after: SHA,
        commits,
        repository: { full_name: 'acme/app' },
    });
}

describe('a webhook delivery', () => {
    test('is named by the header only its forge sends, from any iterable of headers', () => {
        const headers = new Map([
            ['X-GitHub-Event', 'push'],
            ['X-Gitea-Event', 'release'],
        ]);
        const gitea = Delivery.fromHeaders(headers);
        expect([gitea.forge(), gitea.name(), gitea.kind()]).toEqual([
            'forgejo',
            'release',
            'release',
        ]);
        const github = Delivery.fromForge('github', headers);
        expect([github.forge(), github.kind()]).toEqual(['github', 'push']);
        expect(kindOf(() => Delivery.fromForge('gitlab', headers))).toBe('not_an_event');
        expect(kindOf(() => Delivery.fromHeaders([]))).toBe('not_an_event');
        expect(KINDS).toContain('not_an_event');
    });

    test("names each forge's events as the Rust crate does", () => {
        const cases: [string, string, string][] = [
            ['X-GitHub-Event', 'workflow_run_success', 'other'],
            ['X-Forgejo-Event', 'workflow_run_success', 'workflow_run'],
            ['X-Forgejo-Event', 'action_run_', 'other'],
            ['X-Gitea-Event', 'workflow_run', 'workflow_run'],
            ['X-Gitlab-Event', 'push', 'other'],
            ['X-Gitlab-Event', 'Pipeline Hook', 'workflow_run'],
            ['X-GitHub-Event', 'issues', 'issue'],
            ['X-Forgejo-Event', 'issues', 'issue'],
            ['X-GitHub-Event', 'issue', 'other'],
            ['X-Gitlab-Event', 'Issue Hook', 'issue'],
            ['X-Gitlab-Event', 'Confidential Issue Hook', 'issue'],
            ['X-Gitlab-Event', 'issues', 'other'],
            ['X-GitHub-Event', 'create', 'create'],
            ['X-Forgejo-Event', 'create', 'create'],
            ['X-Gitlab-Event', 'create', 'other'],
            ['X-GitHub-Event', 'package', 'package'],
            ['X-GitHub-Event', 'registry_package', 'package'],
            ['X-Forgejo-Event', 'package', 'package'],
            ['X-Forgejo-Event', 'registry_package', 'other'],
            ['X-GitHub-Event', 'repository', 'repository'],
            ['X-GitHub-Event', 'installation_repositories', 'installation_repositories'],
            ['X-Forgejo-Event', 'installation_repositories', 'other'],
            ['X-Forgejo-Event', 'deployment', 'other'],
            ['X-Forgejo-Event', 'merge_group', 'other'],
            ['X-Forgejo-Event', 'secret_scanning_alert', 'other'],
            ['X-Forgejo-Event', 'pull_request_review', 'other'],
            ['X-GitHub-Event', 'pull_request_comment', 'other'],
            ['X-GitHub-Event', 'Note Hook', 'other'],
            ['X-Gitlab-Event', 'issue_comment', 'other'],
            ['X-Gitlab-Event', 'status', 'other'],
        ];
        for (const [header, name, kind] of cases) {
            expect(Delivery.fromHeaders([[header, name]]).kind()).toBe(kind);
        }
        expect(EVENT_KINDS).toEqual([
            'push',
            'release',
            'pull_request',
            'workflow_run',
            'issue',
            'create',
            'package',
            'repository',
            'installation_repositories',
            'milestone',
            'deployment',
            'alert',
            'check',
            'check_suite',
            'review',
            'comment',
            'merge_group',
            'other',
        ]);
        expect(RELEASE_ACTIONS).toEqual(['published', 'edited', 'deleted', 'other']);
        expect(PULL_ACTIONS).toEqual([
            'opened',
            'reopened',
            'pushed',
            'closed',
            'merged',
            'ready',
            'drafted',
            'other',
        ]);
    });

    test('reads its body as bytes or text, within the bytes it is let read', () => {
        const push = Delivery.fromHeaders([['X-GitHub-Event', 'push']]);
        const body = pushed(1);
        const bytes = new TextEncoder().encode(body);
        expect(push.read(bytes)).toBeInstanceOf(Push);
        expect(push.read(bytes, new EventLimits().bytes(bytes.length))).toBeInstanceOf(Push);
        const short = new EventLimits().bytes(bytes.length - 1);
        const tooLong = refused(() => push.read(bytes, short));
        expect([tooLong.kind, tooLong.mostBytes]).toEqual(['too_long', bytes.length - 1]);
        expect(kindOf(() => push.read(body, short))).toBe('too_long');
        expect(kindOf(() => push.read(new Uint8Array([0xff])))).toBe('malformed');
        const ping = Delivery.fromHeaders([['X-GitHub-Event', 'ping']]);
        expect(ping.read('not json', short.bytes(0))).toBeUndefined();
    });

    test('takes a GitHub push of as many commits as GitHub lists as cut short', () => {
        const push = Delivery.fromHeaders([['X-GitHub-Event', 'push']]);
        const read = (count: number, limits?: EventLimits): Push => {
            const found = push.read(pushed(count), limits);
            if (!(found instanceof Push)) {
                throw new TypeError('not a push');
            }
            return found;
        };
        expect(read(GITHUB_PUSHED).cutShort()).toBe(true);
        expect(read(GITHUB_PUSHED - 1).cutShort()).toBe(false);
        expect(read(25).cutShort()).toBe(false);
        const cut = read(3, new EventLimits().commits(2));
        expect([cut.commits().length, cut.paths(), cut.cutShort()]).toEqual([
            2,
            ['f0', 'f1'],
            true,
        ]);
        expect(read(3, new EventLimits().githubPushed(4)).cutShort()).toBe(false);
    });
});

describe('the limits of a delivery', () => {
    test('hold what they are set to, and no less than they may', () => {
        const limits = new EventLimits();
        expect([limits.mostBytes(), limits.mostCommits(), limits.mostGithubPushed()]).toEqual([
            MOST_EVENT_BYTES,
            MOST_PUSHED,
            GITHUB_PUSHED,
        ]);
        const least = limits.bytes(-1).commits(0).githubPushed(0);
        expect([least.mostBytes(), least.mostCommits(), least.mostGithubPushed()]).toEqual([
            0, 1, 1,
        ]);
        const set = limits.bytes(9).commits(7).githubPushed(5);
        expect([set.mostBytes(), set.mostCommits(), set.mostGithubPushed()]).toEqual([9, 7, 5]);
    });
});
