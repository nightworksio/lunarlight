import { describe, expect, test } from 'vitest';

import { answeredJson as answered, driven } from '../../tools/flows.ts';
import {
    Api,
    type Flow,
    ForgeError,
    type HttpResponse,
    Keeping,
    type Kept,
    Listed,
    NewPull,
    On,
    type PullRequest,
} from '@nightworksio/lunarlight-forge';

import {
    Approval,
    Detailed,
    GITHUB_MOST_PULL_COMMITS,
    Merge,
    Merged,
    approve,
    graphqlTakes,
    inMergeQueue,
    type Located,
    labelEvents,
    merge,
    openPulls,
    updateBranch,
    pullCommits,
    pullDetailed,
    keepPull,
    pullsFrom,
    pullsInto,
    pushes,
} from '../src/index.ts';

/** What `flow` finds over `answers`, or what it threw. */
function found<T>(flow: Flow<T>, ...answers: HttpResponse[]): unknown {
    const came = driven(flow, answers[Symbol.iterator]()).came;
    return came !== undefined && 'found' in came ? came.found : came?.failed;
}

const PULL = {
    number: 5,
    title: 'Fix',
    state: 'open',
    html_url: 'https://github.com/acme/app/pull/5',
    created_at: '2026-01-01T00:00:00Z',
};

describe('a pull request read in detail', () => {
    test('names the account with its number', () => {
        const read = Detailed.one(
            'github',
            JSON.stringify({ ...PULL, user: { login: 'ana', id: 7, type: 'User' } }),
        );
        expect(read.author()?.login()).toBe('ana');
        expect(read.author()?.id()).toBe(7);
    });

    test.each([
        [{ private: true }, 'private'],
        [{ private: false, internal: true }, 'internal'],
        [{ private: false }, 'public'],
        [{ visibility: 'PUBLIC' }, 'public'],
        [{ visibility: 'secret' }, 'private'],
        [{}, undefined],
    ])('says who may see its base, as %j flags it', (repo, visibility) => {
        const base = { ref: 'main', repo: { full_name: 'acme/app', ...repo } };
        const read = Detailed.one('forgejo', JSON.stringify({ ...PULL, base }));
        expect(read.baseVisibility()).toBe(visibility);
    });

    test('names on GitLab who merged it as GitLab names them, and no fork where no project', () => {
        const request = {
            iid: 5,
            title: 'Fix',
            state: 'merged',
            web_url: 'https://gitlab.com/acme/app/-/merge_requests/5',
            created_at: '2026-01-01T00:00:00Z',
            merge_user: { username: 'ana', id: 3 },
            merged_by: { username: 'bo', id: 4 },
        };
        const read = Detailed.one('gitlab', JSON.stringify(request));
        expect(read.mergedBy()?.login()).toBe('ana');
        expect(read.fork()).toBeUndefined();
        expect(read.repositoryId()).toBeUndefined();
    });

    test('is asked of GitLab with its diverged commits counted', () => {
        const asked = pullDetailed(Api.gitlab().repository('acme/app'), 5).start();
        expect(asked.url.expose()).toBe(
            'https://gitlab.com/api/v4/projects/acme%2Fapp/merge_requests/5?include_diverged_commits_count=true',
        );
    });
});

describe('the pull requests into one base', () => {
    test('are those GitHub and GitLab list, as they are asked by their base', () => {
        const listed = found(
            pullsInto(Api.github().repository('acme/app'), 'open', 'main'),
            answered([{ ...PULL, base: { ref: 'main' } }]),
        );
        expect(listed).toBeInstanceOf(Listed);
        expect((listed as Listed<unknown>).items()).toHaveLength(1);
    });
});

describe('the pull requests from one head', () => {
    test("are the repository's own of that head, a fork's passed over", () => {
        const pull = (number: number, head: string, from?: string) => ({
            ...PULL,
            number,
            base: { ref: 'main', repo: { full_name: 'acme/app' } },
            head: from === undefined ? { ref: head } : { ref: head, repo: { full_name: from } },
        });
        const page = [
            pull(4, 'x', 'Acme/App'),
            pull(3, 'y', 'acme/app'),
            pull(2, 'x', 'c/app'),
            pull(1, 'x'),
        ];
        for (const api of [Api.github(), Api.codeberg()]) {
            // Forgejo's list ends at an empty page, as it may answer fewer than a page asks.
            const listed = found(
                pullsFrom(api.repository('acme/app'), 'open', 'x'),
                answered(page),
                answered([]),
            );
            const numbers = (listed as Listed<{ number(): number }>)
                .items()
                .map((one) => one.number());
            expect(numbers).toEqual([4, 1]);
        }
        const asked = pullsFrom(Api.github().repository('a.b/c'), 'all', 'feature/1 x').start();
        expect(asked.url.expose()).toBe(
            'https://api.github.com/repos/a.b/c/pulls?state=all&head=a.b:feature%2F1+x&sort=updated&direction=desc&per_page=100',
        );
        const lab = (iid: number, source: number) => ({
            iid,
            title: 't',
            state: 'opened',
            web_url: 'u',
            created_at: '2026-01-01T00:00:00Z',
            source_branch: 'x',
            source_project_id: source,
            target_project_id: 8,
        });
        const gitlab = Api.gitlab().repository('acme/app');
        const listed = found(pullsFrom(gitlab, 'open', 'x'), answered([lab(2, 7), lab(1, 8)]));
        expect((listed as Listed<{ number(): number }>).items().map((one) => one.number())).toEqual(
            [1],
        );
        for (const head of ['', 'a'.repeat(1025)]) {
            expect(() => pullsFrom(gitlab, 'open', head)).toThrow(ForgeError);
        }
    });
});

describe('a pull request of a branch kept up to date', () => {
    const written = 'Why\n\n<!-- r -->';
    const pull = (number: number, login: string, title: string, base: string, body: string) => ({
        ...PULL,
        number,
        title,
        body,
        user: { login },
        base: { ref: base, repo: { full_name: 'acme/app' } },
        head: { ref: 'x', repo: { full_name: 'acme/app' } },
    });
    const github = Api.github().repository('acme/app');
    const asked = new NewPull('Bump', 'x', 'main').body('Why');
    const kept = (...answers: HttpResponse[]) =>
        found(keepPull(github, asked, 'bot', 'r'), ...answers) as Kept<PullRequest>;

    test('is left, edited or made as a comment is', () => {
        const same = kept(answered([pull(3, 'BOT', 'Bump', 'main', written)]));
        expect([same.name(), same.item().number()]).toEqual(['unchanged', 3]);
        for (const [title, base] of [
            ['Old', 'main'],
            ['Bump', 'dev'],
        ] as const) {
            const flow = keepPull(github, asked, 'bot', 'r');
            flow.start();
            const step = flow.answer(answered([pull(3, 'bot', title, base, written)]));
            expect(step.act === 'send' && [step.request.method, step.request.body]).toEqual([
                'PATCH',
                `{"base":"main","body":${JSON.stringify(written)},"title":"Bump"}`,
            ]);
        }
        const made = kept(answered([]), answered(pull(4, 'bot', 'Bump', 'main', written), 201));
        expect([made.name(), made.item().number()]).toEqual(['made', 4]);
    });

    test("is not made beside another's of its branch", () => {
        for (const other of [
            pull(2, 'someone', 'Bump', 'main', written),
            pull(2, 'bot', 'Bump', 'main', 'Why'),
            { ...pull(2, 'bot', 'Bump', 'main', ''), body: null },
        ]) {
            const refused = found(keepPull(github, asked, 'bot', 'r'), answered([other]));
            expect(refused).toBeInstanceOf(ForgeError);
            expect((refused as ForgeError).kind).toBe('conflict');
        }
    });

    test('is kept only as one that may be opened', () => {
        const refused = (asking: NewPull, author = 'bot', marker = 'r'): unknown => {
            try {
                return keepPull(github, asking, author, marker);
            } catch (error) {
                return (error as ForgeError).kind;
            }
        };
        for (const blank of [
            new NewPull('Bump', 'x', 'main'),
            new NewPull('Bump', 'x', 'main', ' '),
            new NewPull(' ', 'x', 'main', 'Why'),
            new NewPull('Bump', '', 'main', 'Why'),
            new NewPull('Bump', 'x', '\t', 'Why'),
        ]) {
            expect(refused(blank)).toBe('empty');
        }
        expect(refused(asked, '')).toBe('bad_name');
        expect(refused(asked, 'bot', 'a--b')).toBe('bad_name');
        expect(refused(new NewPull('Bump', 'x'.repeat(1025), 'main', 'Why'))).toBe('bad_name');
        expect(refused(new NewPull('Bump', 'x'.repeat(1024), 'main', 'Why'))).toBeInstanceOf(
            Keeping,
        );
    });
});

describe('what was done to a pull request', () => {
    test('passes over a GitLab label event of an action neither adding nor taking off', () => {
        const event = {
            id: 1,
            user: null,
            created_at: '2026-01-01T00:00:00Z',
            label: { name: 'bug' },
            action: 'moved',
        };
        const listed = found(
            labelEvents(Api.gitlab().repository('acme/app'), On.pull(5)),
            answered([event]),
        );
        expect((listed as Listed<unknown>).items()).toEqual([]);
    });

    test("refuses Forgejo's push that writes no body as malformed", () => {
        const pull = Detailed.one('forgejo', JSON.stringify(PULL));
        const entry = { id: 1, type: 'pull_push', created_at: '2026-01-01T00:00:00Z' };
        const refused = found(
            pushes(Api.codeberg().repository('acme/app'), pull),
            answered([entry]),
        );
        expect(refused).toBeInstanceOf(ForgeError);
        expect((refused as ForgeError).kind).toBe('malformed');
    });
});

describe('an approval', () => {
    test('names no approver where GitHub names no reviewer', () => {
        const head = 'a'.repeat(40);
        const review = { id: 1, user: null, state: 'APPROVED', commit_id: head };
        const made = found(approve(Api.github().repository('acme/app'), 5, head), answered(review));
        expect(made).toBeInstanceOf(Approval);
        expect((made as Approval).approvedBy()).toEqual([]);
    });
});

describe('a merge and an update', () => {
    const head = 'b'.repeat(40);

    test('are run by any client', async () => {
        const repository = Api.codeberg().repository('acme/app');
        const merged = await merge(repository, 5, new Merge('fast_forward', head)).run(() =>
            Promise.resolve({ status: 200, headers: [], body: '' }),
        );
        expect(merged).toBeInstanceOf(Merged);
        expect(merged.sha()).toBeUndefined();
        await expect(
            updateBranch(repository, 5, 'rebase', head).run(() =>
                Promise.resolve({ status: 200, headers: [], body: '' }),
            ),
        ).resolves.toBeUndefined();
    });

    test("reads GitHub's refused update that says nothing as no conflict", () => {
        const refused = found(updateBranch(Api.github().repository('acme/app'), 5, 'merge', head), {
            status: 422,
            headers: [],
            body: '',
        });
        expect((refused as ForgeError).kind).toBe('answered');
    });
});

describe("a question of GitHub's GraphQL API", () => {
    const repository = Api.github().repository('acme/app');

    test.each([
        [{ data: { repository: null } }, undefined],
        [{ data: { repository: { pullRequest: null } } }, undefined],
        [{ data: { repository: { pullRequest: { isInMergeQueue: true } } } }, true],
    ])('reads whether a pull request waits from %j', (body, waits) => {
        expect(found(inMergeQueue(repository, 5), answered(body))).toBe(waits);
    });

    test('is refused as the forge refuses it, whatever its body says, or one too long', () => {
        const body = { errors: [{ type: 'NOT_FOUND' }] };
        const refused = found(inMergeQueue(repository, 5), answered(body, 500));
        expect((refused as ForgeError).kind).toBe('answered');
        const empty = found(inMergeQueue(repository, 5), { status: 200, headers: [], body: null });
        expect((empty as ForgeError).kind).toBe('too_long');
    });

    test('reads errors that are no list of types as declined', () => {
        const body = { data: null, errors: [{ type: 'NOT_FOUND' }, 'gone'] };
        const refused = found(graphqlTakes(Api.github(), 'x'), answered(body));
        expect((refused as ForgeError).kind).toBe('declined');
    });

    test.each([
        [{ data: { __type: null } }, false],
        [{ data: { __type: { fields: null } } }, false],
    ])('takes no mutation where the schema says %j', (body, taken) => {
        expect(found(graphqlTakes(Api.gitlab(), 'x'), answered(body))).toBe(taken);
    });

    test('is run by any client', async () => {
        const body = JSON.stringify({ data: { __type: { fields: [{ name: 'x' }] } } });
        await expect(
            graphqlTakes(Api.github(), 'x').run(() =>
                Promise.resolve({ status: 200, headers: [], body }),
            ),
        ).resolves.toBe(true);
    });
});

describe('the pull requests open across an owner', () => {
    /** Where each pull request `listing` found is, and the whole listing's total. */
    function where(listing: unknown): unknown {
        const listed = listing as Listed<Located<Detailed>>;
        return {
            found: listed
                .items()
                .map((one) => [one.repository(), one.repositoryId(), one.item().pull().draft()]),
            total: listed.total(),
        };
    }

    test.each([
        ['https://api.github.com/repos/acme/app', 'acme/app'],
        ['https://api.github.com/repos/acme/app/forks', undefined],
        ['https://api.github.com/repos/acme/', undefined],
        ['https://api.github.com/acme/app', undefined],
    ])('name a repository GitHub names %s as %s', (url, path) => {
        const item = { ...PULL, repository_url: url, pull_request: {} };
        const listing = found(openPulls(Api.github().user('acme')), answered({ items: [item] }));
        expect(where(listing)).toEqual({ found: [[path, undefined, false]], total: undefined });
    });

    test("leave out one GitHub's search finds in another owner's repository", () => {
        const items = ['Acme', 'victim', 'acme-labs'].map((owner) => ({
            ...PULL,
            repository_url: `https://api.github.com/repos/${owner}/app`,
            pull_request: {},
        }));
        const listing = found(openPulls(Api.github().organization('acme')), answered({ items }));
        expect(where(listing)).toEqual({
            found: [['Acme/app', undefined, false]],
            total: undefined,
        });
    });

    test('refuse a page with an issue of another shape than a pull request is read in', () => {
        const issue = { ...PULL, repository_url: 'https://api.github.com/repos/acme/app' };
        const ana = Api.github().user('ana');
        expect(where(found(openPulls(ana), answered({ items: [issue] })))).toEqual({
            found: [],
            total: undefined,
        });
        const shapeless = { ...issue, node_id: 5 };
        expect(found(openPulls(ana), answered({ items: [shapeless] }))).toBeInstanceOf(ForgeError);
    });

    test("keep a draft Forgejo's pull request says it is, and a repository it names no path of", () => {
        const item = {
            ...PULL,
            title: 'WIP: fix',
            repository: { id: 3 },
            pull_request: { draft: true },
        };
        const listing = found(
            openPulls(Api.codeberg().organization('acme')),
            answered([item]),
            answered([]),
        );
        expect(where(listing)).toEqual({ found: [[undefined, 3, true]], total: undefined });
    });

    test('name no project where GitLab writes no full reference of one', () => {
        const request = {
            iid: 5,
            title: 'Fix',
            state: 'opened',
            web_url: 'https://gitlab.com/acme/app/-/merge_requests/5',
            created_at: '2026-01-01T00:00:00Z',
        };
        const listing = found(
            openPulls(Api.gitlab().organization('acme')),
            answered([request, { ...request, references: { full: 'acme/app#5' } }]),
        );
        expect(where(listing)).toEqual({
            found: [
                [undefined, undefined, false],
                [undefined, undefined, false],
            ],
            total: undefined,
        });
    });
});

test('as many commits as GitHub lists are never all a pull request has', () => {
    const commit = { sha: 'c', commit: { message: 'm' } };
    const whole = (count: number): unknown => {
        const github = Api.github();
        const wide = github.limits(github.readWithin().items(400));
        const listed = found(pullCommits(wide.repository('a/b'), 5), {
            status: 200,
            // A `Link` that names no next ends the listing, however full the page is.
            headers: [['Link', '<https://api.github.com/x>; rel="prev"']],
            body: JSON.stringify(Array.from({ length: count }, () => commit)),
        });
        return listed instanceof Listed && listed.whole();
    };
    expect(whole(GITHUB_MOST_PULL_COMMITS)).toBe(false);
    expect(whole(GITHUB_MOST_PULL_COMMITS - 1)).toBe(true);
    expect(() => pullCommits(Api.github().repository('a/b'), -1)).toThrow(ForgeError);
});

test('a pull request read whole names the teams asked to review it', () => {
    const read = found(
        pullDetailed(Api.github().repository('acme/app'), 5),
        answered({ ...PULL, requested_teams: [{ slug: 'core' }, { slug: 'docs' }] }),
    );
    expect((read as Detailed).requestedTeams()).toEqual(['core', 'docs']);
});
