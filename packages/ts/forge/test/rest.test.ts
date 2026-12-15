import { inspect } from 'node:util';

import { exposedBody } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import {
    ALERT_STATES,
    ALERT_TOOLS,
    Acting,
    Api,
    DEPLOYMENT_STATES,
    type HttpRequest,
    type HttpResponse,
    MOST_GITLAB_NAMES,
    MOST_NUMBER,
    MOST_PATH,
    OWNER_KINDS,
    SEVERITIES,
    Variable,
    VariableOptions,
} from '../src/index.ts';
import { data, endpoint, graphqlRequest } from '../src/graphql.ts';
import { members, text } from '../src/read.ts';
import { QUERY } from '../src/vulnerabilities.ts';
import { kindOf, refused } from './thrown.ts';

/** A response of `status` and `body`. */
function response(status: number, body: string | Uint8Array | null = ''): HttpResponse {
    return { status, headers: [], body };
}

/** What `request` sends, read as JSON where it is text. */
function sent(request: HttpRequest): unknown {
    const body = exposedBody(request);
    return typeof body === 'string' ? (JSON.parse(body) as unknown) : body;
}

/** The URL `request` asks. */
function url(request: HttpRequest): string {
    return request.url.expose();
}

describe('GraphQL', () => {
    test('is asked beside each kind of REST API', () => {
        const cases: ['github' | 'gitlab', string, string][] = [
            ['github', 'https://api.github.com', 'https://api.github.com/graphql'],
            ['github', 'https://api.acme.ghe.com/', 'https://api.acme.ghe.com/graphql'],
            ['github', 'https://ghe.example/api/v3', 'https://ghe.example/api/graphql'],
            ['gitlab', 'https://gitlab.com/api/v4', 'https://gitlab.com/api/graphql'],
            [
                'gitlab',
                'https://git.example/gitlab/api/v4/',
                'https://git.example/gitlab/api/graphql',
            ],
            ['gitlab', 'https://git.example/api/v3', 'https://git.example/api/v3/graphql'],
        ];
        for (const [forge, rest, graphql] of cases) {
            expect(endpoint(Api.at(forge, rest))).toBe(graphql);
        }
        const asked = graphqlRequest(Api.github(), 'query { viewer { login } }', { a: 1 });
        expect(asked.method).toBe('POST');
        expect(sent(asked)).toEqual({
            query: 'query { viewer { login } }',
            variables: { a: 1 },
        });
        expect(asked.headers.map(([name]) => name)).toContain('Content-Type');
        expect(QUERY).toMatch(/^query\(\$path: ID!, \$first: Int!/);
    });

    test('errors beside a success are declined with what they say', () => {
        const login = (node: Node): string => text(members(node), 'login');
        const read = (body: string): string | undefined =>
            data('github', response(200, body), login);
        expect(read('{"data": {"login": "octo"}}')).toBe('octo');
        expect(read('{"data": null}')).toBeUndefined();
        expect(read('{}')).toBeUndefined();
        const error = refused(() =>
            read(
                '{"data": null, "errors": [{"message": "Pull request is not mergeable"}, {"type": "X"}, {"message": {"a": 1}}, 7]}',
            ),
        );
        expect([error.kind, error.status, error.said]).toEqual([
            'declined',
            200,
            'Pull request is not mergeable; {"a":1}',
        ]);
        const unsaid = refused(() => read('{"errors": [{"type": "X"}]}'));
        expect([unsaid.kind, unsaid.said]).toEqual(['declined', undefined]);
        expect(kindOf(() => read('[]'))).toBe('malformed');
        expect(kindOf(() => read('{"errors": null}'))).toBe('malformed');
        expect(kindOf(() => data('github', response(401, '{}'), login))).toBe('unauthorized');
    });
});

describe('a run started again', () => {
    test('is asked of each forge its own way', () => {
        const github = Api.github().repository('a/b');
        const gitlab = Api.gitlab().project(7);
        const forgejo = Api.codeberg().repository('a/b');
        expect(url(github.rerun(5).start())).toBe(
            'https://api.github.com/repos/a/b/actions/runs/5/rerun',
        );
        expect(url(forgejo.rerun(5).start())).toBe(
            'https://codeberg.org/api/v1/repos/a/b/actions/runs/5/rerun',
        );
        expect(url(github.rerunFailed(5).start())).toBe(
            'https://api.github.com/repos/a/b/actions/runs/5/rerun-failed-jobs',
        );
        expect(url(gitlab.rerunFailed(5).start())).toBe(
            'https://gitlab.com/api/v4/projects/7/pipelines/5/retry',
        );
        expect(url(github.rerunJob(9).start())).toBe(
            'https://api.github.com/repos/a/b/actions/jobs/9/rerun',
        );
        expect(url(gitlab.rerunJob(9).start())).toBe(
            'https://gitlab.com/api/v4/projects/7/jobs/9/retry',
        );
        expect(url(forgejo.rerunJob(9).start())).toBe(
            'https://codeberg.org/api/v1/repos/a/b/actions/jobs/9/rerun',
        );
        const request = github.rerun(5).start();
        expect([request.method, exposedBody(request)]).toEqual(['POST', undefined]);
        expect(kindOf(() => gitlab.rerun(5))).toBe('unsupported');
        expect(kindOf(() => forgejo.rerunFailed(5))).toBe('unsupported');
        for (const past of [
            () => github.rerun(MOST_NUMBER + 1),
            () => github.rerunFailed(-1),
            () => github.rerunJob(1.5),
        ]) {
            expect(kindOf(past)).toBe('bad_name');
        }
    });

    test('is done or refused as the forge answers, whatever its body holds', () => {
        const acting = (): Acting => Api.github().repository('a/b').rerun(5);
        expect(acting().answer(response(201))).toEqual({ act: 'done', found: undefined });
        expect(acting().answer(response(204, new Uint8Array([0xff])))).toEqual({
            act: 'done',
            found: undefined,
        });
        const missing = refused(() => acting().answer(response(404, '{}')));
        expect([missing.kind, missing.status]).toEqual(['missing', 404]);
        expect(kindOf(() => acting().answer(response(403, '{}')))).toBe('forbidden');
        expect(kindOf(() => acting().answer(response(409, '{}')))).toBe('answered');
        expect(kindOf(() => acting().answer(response(200, null)))).toBe('too_long');
    });
});

describe('a variable', () => {
    test('shows its value by its length alone', () => {
        const read = Api.github()
            .repository('a/b')
            .variable('REGION')
            .answer(response(200, '{"name": "REGION", "value": "hunter2é"}'));
        if (read.act !== 'done' || !(read.found instanceof Variable)) {
            throw new Error('no variable was read');
        }
        const variable = read.found;
        expect(variable.value()).toBe('hunter2é');
        expect(JSON.stringify(variable)).not.toContain('hunter2');
        expect(variable.toJSON().value).toBe('9 bytes');
        expect(inspect(variable)).not.toContain('hunter2');
    });

    test('is written as a secret body, its name checked', () => {
        const repository = Api.github().repository('a/b');
        const made = repository.createVariable('REGION', 'eu').start();
        expect(made.body).toBeInstanceOf(Secret);
        expect(sent(made)).toEqual({ name: 'REGION', value: 'eu' });
        expect(kindOf(() => repository.createVariable('..', 'eu'))).toBe('bad_name');
        expect(kindOf(() => repository.updateVariable('', 'eu'))).toBe('bad_name');
        expect(kindOf(() => repository.deleteVariable('a'.repeat(1025)))).toBe('bad_name');
        const gone = repository.deleteVariable('REGION').start();
        expect([gone.method, url(gone)]).toEqual([
            'DELETE',
            'https://api.github.com/repos/a/b/actions/variables/REGION',
        ]);
    });
});

describe("a variable's options", () => {
    test('are each kept as they are asked, and asked of GitLab alone', () => {
        const none = new VariableOptions();
        expect([none.isMasked(), none.isRaw(), none.isProtected()]).toEqual([false, false, false]);
        const all = none.masked().raw().protected();
        expect([all.isMasked(), all.isRaw(), all.isProtected()]).toEqual([true, true, true]);
        const lab = Api.gitlab().repository('g/p');
        expect(sent(lab.createVariable('A', 'b', new VariableOptions().masked()).start())).toEqual({
            key: 'A',
            value: 'b',
            masked: true,
            raw: false,
            protected: false,
        });
        for (const api of [Api.github(), Api.codeberg()]) {
            const repository = api.repository('a/b');
            expect(kindOf(() => repository.createVariable('A', 'b', all))).toBe('unsupported');
            expect(kindOf(() => repository.updateVariable('A', 'b', all))).toBe('unsupported');
        }
    });

    test("a variable is set by GitHub's PATCH and the others' PUT", () => {
        const method = (api: Api): string =>
            api.repository('acme/app').updateVariable('A', 'b').start().method;
        expect([method(Api.github()), method(Api.gitlab()), method(Api.codeberg())]).toEqual([
            'PATCH',
            'PUT',
            'PUT',
        ]);
    });

    test("one that is there is a conflict, GitLab's by what its 400 says", () => {
        const taken = '{"message": {"key": ["REGION has already been taken"]}}';
        const made = (api: Api, status: number, body: string): string | undefined => {
            const flow = api.repository('a/b').createVariable('REGION', 'eu');
            flow.start();
            return kindOf(() => flow.answer(response(status, body)));
        };
        expect(made(Api.gitlab(), 400, taken)).toBe('conflict');
        expect(made(Api.gitlab(), 400, '{}')).toBe('answered');
        expect(made(Api.codeberg(), 400, taken)).toBe('answered');
        expect(made(Api.github(), 409, '{}')).toBe('conflict');
    });
});

describe('an owner', () => {
    test('is named below its API as its forge names it', () => {
        const cases: [Api, 'organization' | 'user', string, string][] = [
            [Api.github(), 'organization', 'acme', 'https://api.github.com/orgs/acme'],
            [Api.github(), 'user', 'octo cat', 'https://api.github.com/users/octo%20cat'],
            [Api.codeberg(), 'organization', 'forgejo', 'https://codeberg.org/api/v1/orgs/forgejo'],
            [
                Api.gitlab(),
                'organization',
                'group/sub',
                'https://gitlab.com/api/v4/groups/group%2Fsub',
            ],
            [Api.gitlab(), 'user', 'root', 'https://gitlab.com/api/v4/users/root'],
        ];
        for (const [api, kind, login, at] of cases) {
            const owner = kind === 'organization' ? api.organization(login) : api.user(login);
            expect([owner.url(), owner.login(), owner.kind(), owner.forge()]).toEqual([
                at,
                login,
                kind,
                api.forge(),
            ]);
            expect(owner.api()).toBe(api);
        }
        const deepest = Array<string>(MOST_GITLAB_NAMES - 1)
            .fill('g')
            .join('/');
        expect(Api.gitlab().organization(deepest).login()).toBe(deepest);
    });

    test('that names nothing or another path is refused', () => {
        const deeper = Array<string>(MOST_GITLAB_NAMES).fill('g').join('/');
        for (const named of [
            () => Api.github().organization('acme/app'),
            () => Api.github().organization(''),
            () => Api.codeberg().organization('..'),
            () => Api.github().user('a/b'),
            () => Api.gitlab().user('group/user'),
            () => Api.gitlab().organization('group//sub'),
            () => Api.gitlab().organization('group/..'),
            () => Api.gitlab().organization(deeper),
            () => Api.gitlab().organization('a'.repeat(MOST_PATH + 1)),
        ]) {
            expect(kindOf(named)).toBe('bad_name');
        }
    });

    test('lists what each forge keeps of it, and refuses what it keeps not', () => {
        expect(kindOf(() => Api.github().organization('acme').packages())).toBe('unsupported');
        expect(kindOf(() => Api.gitlab().user('root').packages())).toBe('unsupported');
        expect(kindOf(() => Api.gitlab().organization('g').activity())).toBe('unsupported');
        expect(kindOf(() => Api.codeberg().user('a').packageVersions('npm', 'x'))).toBe(
            'unsupported',
        );
        expect(kindOf(() => Api.github().user('a').packageVersions('a/b', 'x'))).toBe('bad_name');
        expect(kindOf(() => Api.github().repository('a/b').packages())).toBe('unsupported');
    });
});

describe('a merge queue', () => {
    test('takes a full sha in lower case, and is none on Forgejo', () => {
        const github = Api.github().repository('a/b');
        expect(kindOf(() => github.enqueue(5, 'main'))).toBe('bad_name');
        expect(kindOf(() => github.enqueue(5, 'A'.repeat(40)))).toBe('bad_name');
        expect(kindOf(() => github.dequeue(-1))).toBe('bad_name');
        const forgejo = Api.codeberg().repository('a/b');
        expect(kindOf(() => forgejo.dequeue(5))).toBe('unsupported');
    });
});

describe('the alerts of GitLab', () => {
    test('are asked of a project by its path alone', () => {
        expect(kindOf(() => Api.gitlab().project(7).alerts('all'))).toBe('unsupported');
        expect(kindOf(() => Api.codeberg().repository('a/b').alerts('all'))).toBe('unsupported');
        expect(kindOf(() => Api.github().repository('a/b').alerts('all'))).toBe('unsupported');
        expect(kindOf(() => Api.github().repository('a/b').alerts('all', 'dast'))).toBe(
            'unsupported',
        );
    });

    test('are declined where GitLab lists errors, before a vulnerability is read', () => {
        const listing = Api.gitlab().repository('acme/app').alerts('open');
        listing.start();
        const page =
            '{"data": {"project": {"vulnerabilities": {"nodes": [{"id": "gid://x", "state": "DETECTED", "detectedAt": "2026-01-01T00:00:00Z"}], "pageInfo": {"hasNextPage": false}}}}, "errors": [{"message": "No access"}]}';
        const error = refused(() => listing.answer(response(200, page)));
        expect([error.kind, error.said]).toEqual(['declined', 'No access']);
        listing.start();
        const unread = page.replace(', "errors": [{"message": "No access"}]', '');
        expect(kindOf(() => listing.answer(response(200, unread)))).toBe('malformed');
    });
});

test('the names of each set are those every language holds', () => {
    expect(OWNER_KINDS).toEqual(['organization', 'user']);
    expect(ALERT_STATES).toEqual(['open', 'fixed', 'dismissed', 'other']);
    expect(ALERT_TOOLS).toContain('secret_scanning');
    expect(SEVERITIES).toContain('note');
    expect(DEPLOYMENT_STATES).toContain('in_progress');
});
