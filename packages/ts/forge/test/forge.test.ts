import { inspect } from 'node:util';

import { codes } from '@nightworksio/lunarlight-problem';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test, vi } from 'vitest';

import {
    AGENT,
    Api,
    CODEBERG_API,
    FORGES,
    ForgeError,
    GITHUB_API,
    GITLAB_API,
    type HttpRequest,
    type HttpResponse,
    Issue,
    KINDS,
    Limits,
    MOST_ANSWER_BYTES,
    MOST_ITEMS,
    MOST_NUMBER,
    MOST_PAGES,
    Moment,
    NewIssue,
    NewPull,
    NewRelease,
    PullEdit,
    PullRequest,
    Release,
    Token,
    forgeNamed,
    headerIn,
    publicApi,
    repeats,
    unsent,
} from '../src/index.ts';
import { compact } from '../src/compact.ts';
import { root } from '../src/read.ts';
import { kindOf } from './thrown.ts';

/** The headers of `request`, each as `name: value`, its token shown. */
function shown(request: HttpRequest): string[] {
    return request.headers.map(([name, value]) => `${name}: ${value.expose()}`);
}

/** A response of `status`, `headers` and `body`. */
function response(
    status: number,
    body: string | Uint8Array | null = '',
    headers: readonly (readonly [string, string])[] = [],
): HttpResponse {
    return { status, headers, body };
}

/** The refusal `answered` is to a request for an issue on `forge`. */
function refusal(forge: 'github' | 'gitlab' | 'forgejo', answered: HttpResponse): ForgeError {
    try {
        Api.at(forge, publicApi(forge)).repository('a/b').issue(1).answer(answered);
    } catch (error) {
        if (error instanceof ForgeError) {
            return error;
        }
        throw error;
    }
    throw new Error('it was not refused');
}

describe('an API', () => {
    test('each forge is named and reached at its public instance', () => {
        expect(FORGES.map((forge) => [forgeNamed(forge), publicApi(forge)])).toEqual([
            ['github', GITHUB_API],
            ['gitlab', GITLAB_API],
            ['forgejo', CODEBERG_API],
        ]);
        expect(forgeNamed('gitea')).toBeUndefined();
        expect(Api.github().base()).toBe(GITHUB_API);
        expect(Api.gitlab().forge()).toBe('gitlab');
        expect(Api.codeberg().base()).toBe(CODEBERG_API);
    });

    test('a base is where a token may be sent', () => {
        for (const [given, base] of [
            ['https://ghe.example/api/v3/', 'https://ghe.example/api/v3'],
            ['https://Git.Example:443/api/v4', 'https://Git.Example:443/api/v4'],
            ['https://git.example//', 'https://git.example'],
        ] as const) {
            expect(Api.at('forgejo', given).base()).toBe(base);
            expect(Api.atAllowingHttp('forgejo', given).base()).toBe(base);
        }
        for (const plain of ['http://localhost:3000/api/v1', 'http://git.example/api/v4']) {
            expect(kindOf(() => Api.at('gitlab', plain))).toBe('bad_url');
            expect(Api.atAllowingHttp('gitlab', plain).base()).toBe(plain);
        }
        for (const refused of [
            'ftp://git.example',
            'https://user@git.example',
            'https://git.example/api?x',
            'https://git.example/api#x',
            'not a url',
        ]) {
            expect(kindOf(() => Api.atAllowingHttp('gitlab', refused))).toBe('bad_url');
        }
    });

    test('limits stay within what a forge lists', () => {
        const limits = new Limits();
        expect([limits.pageOn('github'), limits.pageOn('forgejo')]).toEqual([100, 50]);
        expect([limits.mostItems(), limits.mostPages(), limits.mostAnswer()]).toEqual([
            MOST_ITEMS,
            MOST_PAGES,
            MOST_ANSWER_BYTES,
        ]);
        const set = limits.page(500).items(0).pages(0).answer(9);
        expect([set.pageOn('forgejo'), set.mostItems(), set.mostPages(), set.mostAnswer()]).toEqual(
            [100, 1, 1, 9],
        );
        expect(limits.page(0).pageOn('gitlab')).toBe(1);
        expect([limits.mostPage(), set.mostPage(), limits.page(30).mostPage()]).toEqual([
            undefined,
            100,
            30,
        ]);
        expect(limits.answer(-1).mostAnswer()).toBe(0);
        expect(Api.github().limits(set).readWithin()).toBe(set);
    });

    test('each forge is sent its headers and the token as it takes one', () => {
        const token = Secret.of('t0ken');
        const github = Api.github()
            .token(Token.access(token))
            .limits(new Limits(undefined, 1, 1, 7));
        const asked = github.request('GET', `${GITHUB_API}/x`);
        expect(shown(asked)).toEqual([
            'Accept: application/vnd.github+json',
            'X-GitHub-Api-Version: 2022-11-28',
            `User-Agent: ${AGENT}`,
            'Authorization: Bearer t0ken',
        ]);
        expect(asked.mostBytes).toBe(7);
        expect(repeats(asked)).toBe(true);
        expect(shown(Api.github().token(Token.job(token)).request('GET', 'u'))).toContain(
            'Authorization: Bearer t0ken',
        );
        expect(
            shown(Api.gitlab().identified('bot/1').token(Token.access(token)).request('GET', 'u')),
        ).toEqual(['Accept: application/json', 'User-Agent: bot/1', 'Authorization: Bearer t0ken']);
        expect(shown(Api.gitlab().token(Token.job(token)).request('GET', 'u'))[2]).toBe(
            'JOB-TOKEN: t0ken',
        );
        for (const given of [Token.access(token), Token.job(token)]) {
            const forgejo = Api.codeberg().token(given);
            expect(shown(forgejo.request('GET', 'u'))[2]).toBe('Authorization: token t0ken');
            expect(inspect(forgejo, { depth: 9 })).not.toContain('t0ken');
            expect(inspect(forgejo.request('GET', 'u'), { depth: 9 })).not.toContain('t0ken');
            expect(JSON.stringify(forgejo.request('GET', 'u'))).not.toContain('t0ken');
        }
        expect(Api.codeberg().request('GET', 'u').headers).toHaveLength(2);
        const posted = Api.codeberg().request('POST', 'u', '{}');
        expect(repeats(posted)).toBe(false);
        expect(headerIn(posted, 'content-TYPE')?.expose()).toBe('application/json');
        expect(headerIn(posted, 'authorization')).toBeUndefined();
    });

    test('a token a header cannot carry as it is is refused when it is given', () => {
        for (const given of [
            '',
            't0ken\n',
            't0ken\r\nX-Other: 1',
            ' t0ken',
            't0ken ',
            't\u00f6ken',
        ]) {
            for (const token of [Token.access(Secret.of(given)), Token.job(Secret.of(given))]) {
                expect(kindOf(() => Api.gitlab().token(token))).toBe('bad_token');
            }
        }
        expect(Api.github().token(Token.access(Secret.of('a t0ken')))).toBeInstanceOf(Api);
    });

    test("a token shows whether it is a job's and never its secret", () => {
        const token = Token.job(Secret.named('CI_JOB_TOKEN', 't0ken'));
        for (const shown of [
            JSON.stringify(token),
            inspect(token),
            inspect(token, { showHidden: true, depth: 9 }),
            inspect(token, { customInspect: false, depth: 9 }),
        ]) {
            expect(shown).not.toContain('t0ken');
        }
        expect(JSON.stringify(token)).toBe('{"job":true,"secret":"[REDACTED:CI_JOB_TOKEN]"}');
        expect(inspect(Token.access(Secret.of('t0ken')))).toBe(
            "Token { job: false, secret: '[REDACTED]' }",
        );
    });

    test('a repository is named below its API, one segment to a name', () => {
        const github = Api.github().repository('acme/app.rs');
        expect(github.url()).toBe('https://api.github.com/repos/acme/app.rs');
        expect([github.path(), github.forge(), github.api().base()]).toEqual([
            'acme/app.rs',
            'github',
            GITHUB_API,
        ]);
        expect(Api.codeberg().repository('a b/c%dé').url()).toBe(
            'https://codeberg.org/api/v1/repos/a%20b/c%25d%C3%A9',
        );
        expect(Api.gitlab().repository('group/sub/app').url()).toBe(
            'https://gitlab.com/api/v4/projects/group%2Fsub%2Fapp',
        );
        const project = Api.gitlab().project(42);
        expect([project.url(), project.path()]).toEqual([
            'https://gitlab.com/api/v4/projects/42',
            '42',
        ]);
        expect(kindOf(() => Api.github().project(42))).toBe('unsupported');
        for (const id of [-1, 1.5, MOST_NUMBER + 1]) {
            expect(kindOf(() => Api.gitlab().project(id))).toBe('bad_repository');
        }
        expect(Api.gitlab().project(MOST_NUMBER).path()).toBe('9007199254740991');
        for (const [api, path] of [
            [Api.github(), 'acme'],
            [Api.codeberg(), './app'],
            [Api.gitlab(), 'group//app'],
            [Api.gitlab(), Array(23).fill('g').join('/')],
            [Api.github(), `a/${'b'.repeat(1024)}`],
        ] as const) {
            expect(kindOf(() => api.repository(path))).toBe('bad_repository');
        }
        // A path of millions of slashes is refused by its length, before it is cut into names.
        const split = vi.spyOn(String.prototype, 'split');
        try {
            const slashes = '/'.repeat(20 * 1024 * 1024);
            expect(kindOf(() => Api.gitlab().repository(slashes))).toBe('bad_repository');
            expect(split).not.toHaveBeenCalled();
        } finally {
            split.mockRestore();
        }
    });

    test('what is asked is refused before it is sent', () => {
        const github = Api.github().repository('acme/app');
        const gitlab = Api.gitlab().repository('acme/app');
        const forgejo = Api.codeberg().repository('acme/app');
        expect(kindOf(() => github.openIssue(new NewIssue('  ')))).toBe('empty');
        expect(kindOf(() => github.openPull(new NewPull('t', 'h', ' ')))).toBe('empty');
        expect(kindOf(() => github.openPull(new NewPull('t', '', 'b')))).toBe('empty');
        expect(kindOf(() => github.publish(new NewRelease('')))).toBe('empty');
        expect(kindOf(() => github.commentOnPull(1, '\n'))).toBe('empty');
        expect(kindOf(() => forgejo.openIssue(new NewIssue('t').labels(['bug'])))).toBe(
            'unsupported',
        );
        expect(kindOf(() => gitlab.openIssue(new NewIssue('t').labels(['a,b'])))).toBe(
            'unsupported',
        );
        expect(kindOf(() => github.openIssue(new NewIssue('t').labelIds([1])))).toBe('unsupported');
        expect(kindOf(() => gitlab.publish(new NewRelease('v1').prerelease()))).toBe('unsupported');
        expect(kindOf(() => gitlab.publish(new NewRelease('v1').draft()))).toBe('unsupported');
        expect(kindOf(() => github.pulls('all').since(new Date()))).toBe('unsupported');
        for (const name of ['', '.', '..', 'a'.repeat(1025)]) {
            expect(kindOf(() => github.commit(name))).toBe('bad_name');
            expect(kindOf(() => github.release(name))).toBe('bad_name');
        }
        expect(kindOf(() => github.commits(''))).toBe('bad_name');
        expect(kindOf(() => github.commits('a'.repeat(1025)))).toBe('bad_name');
        for (const number of [-1, 0.5, Number.NaN, MOST_NUMBER + 1]) {
            expect(kindOf(() => github.issue(number))).toBe('bad_name');
            expect(kindOf(() => gitlab.commentOnPull(number, 'hi'))).toBe('bad_name');
            expect(kindOf(() => forgejo.openIssue(new NewIssue('t').labelIds([number])))).toBe(
                'bad_name',
            );
        }
        expect(github.issue(MOST_NUMBER).start().url.expose()).toMatch(
            /\/issues\/9007199254740991$/,
        );
        expect(github.commits('feature/a b&c*~..').start().url.expose()).toMatch(
            /&sha=feature%2Fa\+b%26c\*%7E\.\.$/,
        );
        expect(github.commit('v1.0/rc').start().url.expose()).toMatch(/\/commits\/v1\.0%2Frc$/);
        expect(Api.codeberg().repository('a/b').commit('x').start().url.expose()).toMatch(
            /\/git\/commits\/x$/,
        );
    });

    test('a pull request is edited and closed as each forge takes it', () => {
        const github = Api.github().repository('a/b');
        const gitlab = Api.gitlab().repository('a/b');
        const forgejo = Api.codeberg().repository('a/b');
        const edit = new PullEdit().title('T').body('').base('dev');
        const shown = (request: { method: string; url: { expose(): string }; body?: unknown }) => [
            request.method,
            request.url.expose(),
            request.body,
        ];
        expect(shown(github.editPull(5, edit).start())).toEqual([
            'PATCH',
            'https://api.github.com/repos/a/b/pulls/5',
            '{"base":"dev","body":"","title":"T"}',
        ]);
        expect(shown(gitlab.editPull(5, edit).start())).toEqual([
            'PUT',
            'https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5',
            '{"description":"","target_branch":"dev","title":"T"}',
        ]);
        expect(github.editPull(5, new PullEdit().body('b')).start().body).toBe('{"body":"b"}');
        expect(github.editPull(5, new PullEdit().base('dev')).start().body).toBe('{"base":"dev"}');
        expect(github.editPull(5, new PullEdit('T')).start().body).toBe('{"title":"T"}');
        expect(forgejo.closePull(5).start().body).toBe('{"state":"closed"}');
        expect(gitlab.closePull(5).start().body).toBe('{"state_event":"close"}');
        for (const nothing of [
            new PullEdit(),
            new PullEdit(' '),
            new PullEdit().base(''),
            edit.base('\t'),
            edit.title('\n'),
        ]) {
            expect(kindOf(() => github.editPull(5, nothing))).toBe('empty');
        }
        expect(kindOf(() => github.editPull(MOST_NUMBER + 1, edit))).toBe('bad_name');
        expect(kindOf(() => gitlab.closePull(-1))).toBe('bad_name');
    });

    test('a body is written as the Rust crate writes one', () => {
        const github = Api.github().repository('acme/app');
        const release = new NewRelease('v1')
            .target('main')
            .name('One')
            .body('é\n"')
            .draft()
            .prerelease();
        expect(github.publish(release).start().body).toBe(
            '{"body":"é\\n\\"","draft":true,"name":"One","prerelease":true,"tag_name":"v1","target_commitish":"main"}',
        );
        const pull = new NewPull('t', 'h', 'b').body('x').draft();
        expect(github.openPull(pull).start().body).toBe(
            '{"base":"b","body":"x","draft":true,"head":"h","title":"t"}',
        );
        expect(
            Api.codeberg()
                .repository('a/b')
                .openIssue(new NewIssue('t').labelIds([3, 4]))
                .start().body,
        ).toBe('{"labels":[3,4],"title":"t"}');
        expect(github.commentOnIssue(1, 'hi').start().url.expose()).toMatch(
            /\/issues\/1\/comments$/,
        );
        expect(Api.gitlab().repository('a/b').commentOnPull(1, 'hi').start().url.expose()).toMatch(
            /\/merge_requests\/1\/notes$/,
        );
    });
});

describe('a request of a path below an API', () => {
    const api = Api.at('gitlab', 'https://git.example/api/v4/').token(
        Token.access(Secret.of('t0ken')),
    );

    test.each([
        '/',
        '/version',
        '/projects/acme%2Fapp/jobs?per_page=100&scope[]="failed"&at=a//b/../c',
        '/projects/1/repository/files/a..b%2F.c%2F...',
        '/user@host:80/[a]~',
        '/groups/a/',
    ])('goes to %s with the token', (path) => {
        const request = api.asking('GET', path);
        expect(request.url.expose()).toBe(`https://git.example/api/v4${path}`);
        expect(shown(request)).toEqual([
            'Accept: application/json',
            `User-Agent: ${AGENT}`,
            'Authorization: Bearer t0ken',
        ]);
        expect(inspect(request, { depth: 9 })).not.toContain('t0ken');
        expect(request.body).toBeUndefined();
    });

    test('carries the body it is given', () => {
        const request = api.asking('PATCH', '/projects/1', '{"a":1}');
        expect([request.method, request.body]).toEqual(['PATCH', '{"a":1}']);
        expect(shown(request)).toContain('Content-Type: application/json');
    });

    test.each([
        '',
        'rate_limit',
        '?a=b',
        'https://evil.example/',
        '//evil.example/',
        '/a//b',
        '/\\evil.example/',
        '\\evil.example/',
        '@evil.example/',
        ':t0ken@evil.example/',
        '.evil.example/',
        ':8443/a',
        '/..',
        '/../v4/user',
        '/a/./b',
        '/a/%2e%2E/b',
        '/a/.%2e',
        '/a%2f..%2Fb',
        '/a%5C..%5cb',
        '/a%2f%2e',
        '/a#b',
        '/a/..?b',
        '/a%2f..?b',
        '/a?b#c',
        '/a?b\\c',
        '/a b',
        '/a?b c',
        '/a\r\nHost: evil.example',
        '/a?b\n',
        '/a\tb',
        '/a\0',
        '/a?\u007f',
        '/\u00e9',
        '/a?\u00e9',
    ])('is refused where it leads elsewhere, as %j', (path) => {
        // A base of no path of its own is the one a host could be written on to.
        for (const one of [Api.github(), Api.at('github', 'https://ghe.example/api/v3')]) {
            expect(kindOf(() => one.asking('GET', path))).toBe('bad_path');
        }
    });
});

describe('an answer', () => {
    test('a rate limit is told from a refused token', () => {
        for (const [forge, status, headers, body, kind] of [
            ['gitlab', 429, [], '', 'rate_limited'],
            ['github', 403, [['x-ratelimit-remaining', '0']], '', 'rate_limited'],
            ['gitlab', 403, [['retry-after', '30']], '', 'rate_limited'],
            [
                'github',
                403,
                [],
                '{"message":"You have exceeded a secondary Rate Limit."}',
                'rate_limited',
            ],
            ['gitlab', 403, [], '{"message":"Rate limit exceeded"}', 'forbidden'],
            ['github', 403, [['x-ratelimit-remaining', '12']], '', 'forbidden'],
            ['github', 403, [], '', 'forbidden'],
            ['github', 401, [], '{"message":"Bad credentials"}', 'unauthorized'],
            ['github', 500, [], '', 'answered'],
        ] as const) {
            const error = refusal(forge, response(status, body, headers));
            expect([error.kind, error.status]).toEqual([kind, status]);
        }
        const limited = refusal(
            'gitlab',
            response(429, '{"message":"slow down"}', [['retry-after', '30']]),
        );
        expect(limited.retryAfter).toBe(30_000_000_000n);
        expect(limited.message).toBe(
            "the forge's rate limit was reached (429); it resets in 30s: slow down",
        );
        expect(refusal('forgejo', response(429)).retryAfter).toBeUndefined();
    });

    test("a GitHub refusal that names the rate limit is the rate limit's on a 403 alone", () => {
        const said = '{"message":"API rate limit exceeded for 1.2.3.4"}';
        expect(refusal('github', response(403, said)).kind).toBe('rate_limited');
        expect(refusal('github', response(422, said)).kind).toBe('answered');
    });

    test('what the forge said is kept short and withheld', () => {
        const said = (body: string | Uint8Array | null) =>
            refusal('github', response(422, body)).answered;
        expect(said('{"message":"Validation Failed","errors":[]}')).toBe('Validation Failed');
        expect(said('{"message":{"title":["can\'t be blank"]}}')).toBe(
            '{"title":["can\'t be blank"]}',
        );
        expect(said('{"error":"insufficient_scope"}')).toBe('insufficient_scope');
        expect(said('{"message":null,"error":"x"}')).toBe('x');
        expect(said(new TextEncoder().encode('{"error":"bytes"}'))).toBe('bytes');
        for (const nothing of [
            '{"message":"  "}',
            '{"other":1}',
            'not json',
            '[1]',
            '{"message":"a","message":"b"}',
            '{"message":"a","error":"b","error":"c"}',
            '{"message":1e400}',
            new Uint8Array([0x7b, 0xff, 0x7d]),
            null,
        ]) {
            expect(said(nothing)).toBeUndefined();
        }
        expect(said('{"other":1,"other":2,"message":"b"}')).toBe('b');
        expect(Array.from(said(`{"message":"${'é'.repeat(520)}"}`) ?? '')).toHaveLength(512);
        expect(said('{"message":"bad token: password=hunter2"}')).not.toContain('hunter2');
        // A URL's password is known by the `@` after it, which the cut takes away: it is withheld first.
        const password = 'x'.repeat(512);
        expect(said(`{"message":"refused https://ana:${password}@host.example"}`)).toBe(
            'refused https://[REDACTED]@host.example',
        );
    });

    test('a message that is no text is written as the Rust crate writes it', () => {
        const said = (message: string) =>
            refusal('github', response(422, `{"message":${message}}`)).answered;
        for (const [message, written] of [
            ['{"b":1,"a":[true,false,null],"b":2}', '{"a":[true,false,null],"b":2}'],
            [
                '[18446744073709551615,-9223372036854775808,18446744073709551616,-9223372036854775809]',
                '[18446744073709551615,-9223372036854775808,1.8446744073709552e+19,-9.223372036854776e+18]',
            ],
            [
                '[-0,0,1.0,1e2,0.1,1.5e-7,0.00001,1e16,1e15,123456789012345678e-3,-2.5,1e-400]',
                '[-0.0,0,1.0,100.0,0.1,1.5e-7,0.00001,1e+16,1000000000000000.0,123456789012345.67,-2.5,0.0]',
            ],
            [
                '[5e-324,1.7976931348623157e308,0.000001,1234.5e10]',
                '[5e-324,1.7976931348623157e+308,1e-6,12345000000000.0]',
            ],
            [
                '[99999999999999999999,-9999999999999999999,100000000000000000000,1234567890123456.7]',
                '[1e+20,-1e+19,1e+20,1234567890123456.8]',
            ],
            ['["\\u0001"]', '["\\u0001"]'],
            ['{"ab":1,"a":2}', '{"a":2,"ab":1}'],
            ['{"é":1,"z":2,"\\ud83d\\ude00":3,"\\uffff":4}', '{"z":2,"é":1,"\\uffff":4,"😀":3}'],
        ] as const) {
            expect(said(message)).toBe(written.replace('\\uffff', '￿'));
        }
        expect(said('1e400')).toBeUndefined();
        expect(compact(root('"x"'))).toBe('"x"');
    });

    test('a success is read whole', () => {
        const issue = Api.github().repository('a/b').issue(1);
        expect(kindOf(() => issue.answer(response(200, null)))).toBe('too_long');
        expect(kindOf(() => issue.answer(response(200, '{')))).toBe('malformed');
        expect(kindOf(() => issue.answer(response(200, new Uint8Array([0xff]))))).toBe('malformed');
        const create = Api.github().repository('a/b').openIssue(new NewIssue('t'));
        const pull =
            '{"number":1,"title":"t","html_url":"u","state":"open","created_at":"2026-01-01T00:00:00Z","pull_request":{}}';
        expect(kindOf(() => create.answer(response(201, pull)))).toBe('malformed');
        expect(issue.answer(response(404))).toEqual({ act: 'done', found: undefined });
    });

    test('a flow is run with any client', async () => {
        const release = await Api.github()
            .repository('a/b')
            .release('v1')
            .run(() => response(200, '{"tag_name":"v1","html_url":"u"}'));
        expect(release).toBeInstanceOf(Release);
        expect([
            release?.tag(),
            release?.name(),
            release?.body(),
            release?.draft(),
            release?.prerelease(),
            release?.upcoming(),
            release?.url(),
            release?.created(),
            release?.published(),
        ]).toEqual([
            'v1',
            undefined,
            undefined,
            false,
            false,
            undefined,
            'u',
            undefined,
            undefined,
        ]);
        const asked: string[] = [];
        const listed = await Api.github()
            .limits(new Limits(1))
            .repository('a/b')
            .releases()
            .run((request) => {
                asked.push(request.url.expose());
                return Promise.resolve(
                    response(200, asked.length < 3 ? '[{"tag_name":"v","html_url":"u"}]' : '[]'),
                );
            });
        expect([listed?.items().length, listed?.whole(), asked.length]).toEqual([2, true, 3]);
        const made = await Api.gitlab()
            .repository('a/b')
            .commentOnIssue(3, 'hi')
            .run(() => response(201, '{"id":7,"body":null,"created_at":"2026-01-01T00:00:00Z"}'));
        expect([made.id(), made.body(), made.url(), made.author()]).toEqual([
            7,
            '',
            undefined,
            undefined,
        ]);
        await expect(
            Api.github()
                .repository('a/b')
                .issue(1)
                .run(() => {
                    throw ForgeError.unanswered('timed_out');
                }),
        ).rejects.toThrow('nothing answered: the forge did not answer in time');
    });

    test('an answer is read as strictly as Rust reads it', () => {
        const issue = (members: string) =>
            Issue.one(
                'github',
                `{"number":1,"title":"t","html_url":"u","state":"open","created_at":"2026-01-01T00:00:00Z"${members}}`,
            );
        expect(issue(',"labels":[{"name":"a","color":1}],"other":1,"other":2')).toBeInstanceOf(
            Issue,
        );
        for (const members of [
            ',"title":"again"',
            ',"labels":null',
            ',"labels":[{"name":1}]',
            ',"number":-1',
            ',"number":1.0',
            ',"number":"1"',
            ',"number":9007199254740992',
            ',"body":1',
            ',"user":{"login":null}',
            ',"user":1',
            ',"updated_at":"yesterday"',
            ',"labels":{}',
            ',"state":"gone"',
        ]) {
            expect(
                kindOf(() => issue(members)),
                members,
            ).toBe('malformed');
        }
        expect(kindOf(() => Issue.one('github', '[]'))).toBe('malformed');
        expect(kindOf(() => Issue.weighed('github', '{}'))).toBe('malformed');
        const nested = `${'['.repeat(127)}${']'.repeat(127)}`;
        expect(kindOf(() => Issue.weighed('github', `[${nested}]`))).toBe('malformed');
        const release = (members: string) =>
            Release.one('gitlab', `{"tag_name":"v1","_links":{"self":"u"}${members}}`);
        expect(release(',"upcoming_release":true').upcoming()).toBe(true);
        expect(release(',"upcoming_release":null').upcoming()).toBeUndefined();
        expect(kindOf(() => release(',"upcoming_release":"yes"'))).toBe('malformed');
        expect(
            kindOf(() => Release.one('github', '{"tag_name":"v1","html_url":"u","draft":null}')),
        ).toBe('malformed');
        const merge = (state: string) =>
            PullRequest.one(
                'gitlab',
                `{"iid":1,"title":"t","web_url":"u","state":"${state}","created_at":"2026-01-01T00:00:00Z","work_in_progress":true,"merged_by":{"username":"a"},"merge_user":{"username":"b-bot"}}`,
            );
        expect([merge('locked').state(), merge('locked').draft()]).toEqual(['open', true]);
        expect(merge('merged').mergedBy()?.login()).toBe('b-bot');
        expect(merge('merged').mergedBy()?.bot()).toBe(true);
        expect(kindOf(() => merge('gone'))).toBe('malformed');
        const hub = (title: string, forge: 'github' | 'forgejo') =>
            PullRequest.one(
                forge,
                `{"number":1,"title":"${title}","html_url":"u","state":"closed","created_at":"2026-01-01T00:00:00Z","merged_at":"2026-01-02T00:00:00Z","head":{"ref":"h","sha":"s"}}`,
            );
        expect([hub('wip: x', 'forgejo').draft(), hub('wip: x', 'github').draft()]).toEqual([
            true,
            false,
        ]);
        expect([hub('x', 'github').state(), hub('x', 'github').headSha()]).toEqual(['merged', 's']);
    });

    test('an error says what went wrong and explains itself', () => {
        const { FORGE: code } = codes('https://acme.example/errors', {
            FORGE: { code: 'ACME-8', status: 502, title: 'Forge', docs: 'Look.' },
        });
        const sentences = new Set<string>();
        for (const kind of KINDS) {
            const error = new ForgeError(kind);
            sentences.add(error.message);
            const problem = error.explain(code);
            expect(problem.what).not.toBe('');
            expect(problem.detail).toBe(error.message);
        }
        expect(sentences.size).toBe(KINDS.length);
        expect(new ForgeError('elsewhere', { origin: 'https://other.example' }).message).toMatch(
            / at https:\/\/other\.example$/,
        );
        const unanswered = ForgeError.unanswered('timed_out');
        expect([unanswered.kind, unanswered.unanswered]).toEqual(['unanswered', 'timed_out']);
        expect(
            (['refused', 'unconnected', 'broken', 'timed_out'] as const).map((why) => unsent(why)),
        ).toEqual([true, true, false, false]);
    });
});

describe('a moment', () => {
    test('is read as the Rust crate reads one', () => {
        for (const [written, read] of [
            ['2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z'],
            ['2026-01-01t00:00Z', '2026-01-01T00:00:00Z'],
            ['2026-01-01 00Z', '2026-01-01T00:00:00Z'],
            ['20260101T000000Z', '2026-01-01T00:00:00Z'],
            ['2026-01-01T00:00:00,5+01', '2025-12-31T23:00:00.5Z'],
            ['2026-01-01T00:00:60Z', '2026-01-01T00:00:59Z'],
            ['2024-02-29T00:00:00Z', '2024-02-29T00:00:00Z'],
            ['+002026-01-01T00:00:00Z', '2026-01-01T00:00:00Z'],
            ['-009999-01-02T01:59:59Z', '-009999-01-02T01:59:59Z'],
            ['9999-12-30T22:00:00.999999999Z', '9999-12-30T22:00:00.999999999Z'],
            ['2026-01-01T00:00:00+25:59:59', '2025-12-30T22:00:01Z'],
            ['2026-01-01T00:00:00-0130', '2026-01-01T01:30:00Z'],
            ['2026-01-01T00:00:00+01:30:00.5', '2025-12-31T22:29:59Z'],
            ['0000-01-01T00:00:00Z', '0000-01-01T00:00:00Z'],
            ['2026-01-01T10:00:00.081+01:00', '2026-01-01T09:00:00.081Z'],
            ['2026-01-01T00:00:00Z[UTC]', '2026-01-01T00:00:00Z'],
            ['2026-01-01T00:00:00Z[!Europe/Amsterdam][u-ca=iso8601]', '2026-01-01T00:00:00Z'],
            ['2026-01-01T00:00:00Z[+01:00]', '2026-01-01T00:00:00Z'],
            ['2026-01-01T00:00:00Z[u-ca=iso8601]', '2026-01-01T00:00:00Z'],
        ] as const) {
            expect(Moment.parse(written)?.toString(), written).toBe(read);
        }
        for (const refused of [
            '2026-01-01T00:00:61Z',
            '2026-02-29T00:00:00Z',
            '2026-13-01T00:00:00Z',
            '2026-04-31T00:00:00Z',
            '-000000-01-01T00:00:00Z',
            '-009999-01-02T01:59:58Z',
            '9999-12-30T22:00:01Z',
            '2026-01-01T00:00:00+26',
            '2026-01-01T00:00:00+01:60',
            '2026-01-01T00:00:00.1234567891Z',
            '2026-01-01T24:00:00Z',
            '2026-01-01T00:60:00Z',
            '2026-01-01T00:00:00',
            '2026-01-01Z',
            '2026-01-01T00:00:00.Z',
            '2026-01-01T00:00:00+01:0030',
            '2026-01-01T00:00:00Z[',
            '2026-01-01T00:00:00Z[+26:00]',
            '2026-01-01T00:00:00Z[UTC][!u-ca=iso8601]',
            '2026-01-01T00:00:00Z[UTC/]',
            '2026-01-01T00:00:00Z[1]',
        ]) {
            expect(Moment.parse(refused), refused).toBeUndefined();
        }
    });

    test('is one with a date', () => {
        const at = new Date(Date.UTC(1969, 11, 31, 23, 59, 59, 250));
        const moment = Moment.of(at);
        expect([moment.epochNanoseconds, moment.toString()]).toEqual([
            -750_000_000n,
            '1969-12-31T23:59:59.25Z',
        ]);
        expect(moment.toDate()).toEqual(at);
        expect(JSON.stringify({ at: moment })).toBe('{"at":"1969-12-31T23:59:59.25Z"}');
        expect(
            Api.gitlab().repository('a/b').issues('open').since(moment).start().url.expose(),
        ).toMatch(/&updated_after=1969-12-31T23:59:59\.25Z$/);
        expect(Api.github().repository('a/b').issues('all').since(at).start().url.expose()).toMatch(
            /&since=1969-12-31T23:59:59\.25Z$/,
        );
    });
});

describe('a listing', () => {
    test('goes page by page below its API alone', () => {
        const listing = Api.at('github', 'https://ghe.example/api/v3')
            .limits(new Limits(1, 3, 9))
            .repository('a/b')
            .releases();
        const page = '[{"tag_name":"v","html_url":"u"}]';
        const first = listing.start();
        expect(first.url.expose()).toBe('https://ghe.example/api/v3/repos/a/b/releases?per_page=1');
        const next = listing.answer(
            response(200, page, [['Link', '<releases?per_page=1&page=2>; rel=next']]),
        );
        expect(next.act === 'send' && next.request.url.expose()).toBe(
            'https://ghe.example/api/v3/repos/a/b/releases?per_page=1&page=2',
        );
        // A page the forge led to is held as a secret but its origin, as it may be signed.
        expect(next.act === 'send' && next.request.url.redacted()).toBe(
            'https://ghe.example[REDACTED:a URL the service led to]',
        );
        expect(first.url.redacted()).toBe(first.url.expose());
        expect(kindOf(() => listing.answer(response(200, page, [['Link', 'next']])))).toBe(
            'bad_link',
        );
        listing.start();
        const elsewhere = (link: string) => {
            try {
                listing.answer(response(200, page, [['Link', `<${link}>; rel=next`]]));
            } catch (error) {
                return error instanceof ForgeError ? [error.kind, error.origin] : error;
            }
            return undefined;
        };
        expect(elsewhere('https://other.example/api/v3/x')).toEqual([
            'elsewhere',
            'https://other.example',
        ]);
        expect(elsewhere('/api/v4/x')).toEqual(['elsewhere', 'https://ghe.example']);
        expect(elsewhere('mailto:a@b')).toEqual(['elsewhere', undefined]);
        // A next page at no origin is at none that is the API's.
        expect(elsewhere('http://[')).toEqual(['elsewhere', undefined]);
        // A client reads `%2e%2e` as `..`, and the path it sends climbs out of the API.
        expect(elsewhere('/api/v3/repos/a/b/%2e%2e/x')).toEqual([
            'elsewhere',
            'https://ghe.example',
        ]);
        listing.start();
        listing.answer(response(200, page));
        listing.answer(response(200, page));
        const stopped = listing.answer(response(200, page));
        expect(stopped).toMatchObject({ act: 'done' });
        expect(
            stopped.act === 'done' ? [stopped.found?.items().length, stopped.found?.whole()] : [],
        ).toEqual([3, false]);
        listing.start();
        expect(kindOf(() => listing.answer(response(500)))).toBe('answered');
        const forgejo = Api.codeberg().repository('a/b').releases();
        forgejo.start();
        const following = forgejo.answer(response(200, page));
        expect(following.act === 'send' && following.request.url.expose()).toBe(
            'https://codeberg.org/api/v1/repos/a/b/releases?limit=50&page=2',
        );
        expect(kindOf(() => forgejo.answer(response(404)))).toBe('answered');
        forgejo.start();
        expect(forgejo.answer(response(404))).toEqual({ act: 'done', found: undefined });
    });
});

describe('what is made and read of a pull request and a commit', () => {
    const MERGE_REQUEST = {
        id: 1000,
        iid: 4,
        title: 'Refactor',
        description: 'Text',
        state: 'opened',
        web_url: 'https://gitlab.com/acme/app/-/merge_requests/4',
        author: { username: 'dev' },
        draft: false,
        created_at: '2026-01-01T00:00:00Z',
        source_branch: 'refactor',
        target_branch: 'main',
        sha: 'ccc',
        labels: [],
    };

    test('a pull request opened is read from the answer', () => {
        const body =
            '{"number":12,"title":"Bump","body":null,"state":"open","html_url":"https://github.com/acme/app/pull/12","user":{"login":"dev","type":"User"},"draft":false,"created_at":"2026-01-01T00:00:00Z","base":{"ref":"main","sha":"aaa"},"head":{"ref":"deps","sha":"bbb"},"labels":[]}';
        const step = Api.github()
            .repository('acme/app')
            .openPull(new NewPull('Bump', 'deps', 'main'))
            .answer(response(201, body));
        expect(step.act === 'done' ? step.found.number() : undefined).toBe(12);
    });

    test('a merge request opened is open, and one whose number is written as text is refused', () => {
        const pull = Api.gitlab().repository('acme/app').pull(4);
        const step = pull.answer(response(200, JSON.stringify(MERGE_REQUEST)));
        expect(step.act === 'done' ? step.found?.state() : undefined).toBe('open');
        const texted = JSON.stringify({ ...MERGE_REQUEST, iid: '4' });
        expect(kindOf(() => pull.answer(response(200, texted)))).toBe('malformed');
    });

    test('a commit on GitLab names whom it can of its author', () => {
        const commit = Api.gitlab().repository('acme/app').commit('def456');
        for (const [named, name, email] of [
            [{ author_name: 'Ada' }, 'Ada', ''],
            [{ author_email: 'ada@example.com' }, '', 'ada@example.com'],
        ] as const) {
            const body = JSON.stringify({
                id: 'def456',
                message: 'Fix',
                parent_ids: [],
                web_url: 'https://gitlab.com/acme/app/-/commit/def456',
                ...named,
            });
            const step = commit.answer(response(200, body));
            const author = step.act === 'done' ? step.found?.author() : undefined;
            expect([author?.name(), author?.email()]).toEqual([name, email]);
        }
    });

    test('the last commit that changed a path is asked as one page of one, the path held first', () => {
        const asked = 'sha=feature%2Fx&path=state%2Fa+b.json';
        const tail = 'stat=false&verification=false&files=false';
        for (const [api, url] of [
            [Api.github(), `https://api.github.com/repos/a/b/commits?per_page=1&${asked}`],
            [
                Api.gitlab(),
                'https://gitlab.com/api/v4/projects/a%2Fb/repository/commits?per_page=1&ref_name=feature%2Fx&path=state%2Fa+b.json',
            ],
            [
                Api.codeberg(),
                `https://codeberg.org/api/v1/repos/a/b/commits?limit=1&${tail}&${asked}`,
            ],
        ] as const) {
            const request = api.repository('a/b').lastCommit('feature/x', 'state/a b.json').start();
            expect([request.method, request.url.expose()]).toEqual(['GET', url]);
        }
        const github = Api.github().repository('a/b');
        for (const [reference, path, kind] of [
            ['', 'a', 'bad_name'],
            ['main', '', 'bad_path'],
            ['main', 'a/../b', 'bad_path'],
            ['', '', 'bad_path'],
        ] as const) {
            expect(
                kindOf(() => github.lastCommit(reference, path)),
                `${reference} ${path}`,
            ).toBe(kind);
        }
    });

    test('the last commit is the first listed, and nothing where none is', () => {
        const commit = (id: string): string =>
            JSON.stringify({ id, message: 'Fix', parent_ids: [], committer_name: 'Bob' });
        const last = Api.gitlab().repository('acme/app').lastCommit('main', 'a');
        const found = last.answer(response(200, `[${commit('new')},${commit('old')}]`));
        expect(found.act === 'done' ? found.found?.sha() : undefined).toBe('new');
        expect(found.act === 'done' ? found.found?.committer()?.name() : undefined).toBe('Bob');
        expect(last.answer(response(200, '[]'))).toEqual({ act: 'done', found: undefined });
        expect(last.answer(response(404, ''))).toEqual({ act: 'done', found: undefined });
        for (const body of ['{}', commit('one'), `[${commit('new')},{"id":1}]`, '[1]']) {
            expect(
                kindOf(() => last.answer(response(200, body))),
                body,
            ).toBe('malformed');
        }
        expect(kindOf(() => last.answer(response(409, '{}')))).toBe('answered');
    });
});
