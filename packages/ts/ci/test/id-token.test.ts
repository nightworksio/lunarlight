// What the vectors do not show of the run's ID token: each CI told by its variable, what printing a
// request shows, the flow, and how each refusal is said and explained.
import { inspect } from 'node:util';

import { type BaseFault, Credential, HttpError } from '@nightworksio/lunarlight-http';
import { codes } from '@nightworksio/lunarlight-problem';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    Asking,
    CIS,
    type Ci,
    ID_TOKEN_KINDS,
    IdTokenError,
    type IdTokenKind,
    detect,
    idToken,
    unreachable,
    variable,
} from '../src/index.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

const REQUEST_TOKEN = 'an-invented-request-token';

/** An invented JWT whose claims are `claims`. */
function jwt(claims: string): string {
    const part = (text: string) => base64url(new TextEncoder().encode(text));
    return [part('{"alg":"RS256"}'), part(claims), part('an invented signature')].join('.');
}

function asked(): Asking {
    const found = idToken({
        GITHUB_ACTIONS: 'true',
        ACTIONS_ID_TOKEN_REQUEST_URL: 'https://token.example/idtoken?api-version=2.0',
        ACTIONS_ID_TOKEN_REQUEST_TOKEN: REQUEST_TOKEN,
    });
    expect(found).toBeInstanceOf(Asking);
    return found as Asking;
}

test('each CI is told by its own variable, in the crate’s order', () => {
    const marked: Readonly<Record<string, string>> = {
        FORGEJO_ACTIONS: 'true',
        GITEA_ACTIONS: 'true',
        GITHUB_ACTIONS: 'true',
        GITLAB_CI: 'true',
        BUILDKITE: 'true',
        CIRCLECI: 'true',
        TF_BUILD: 'True',
        BITBUCKET_BUILD_NUMBER: '7',
        BUILD_TAG: 'jenkins-app-7',
    };
    expect(Object.entries(marked).map(([name, value]) => detect({ [name]: value }))).toEqual(CIS);
    expect(detect(marked)).toBe('forgejo_actions');
    expect(detect({ GITHUB_ACTIONS: 'false', TF_BUILD: '' })).toBeUndefined();
    expect(variable({ A: '' }, 'A')).toBeUndefined();
    expect(variable({}, 'toString')).toBeUndefined();
    expect(variable({ A: 'b' }, 'A')).toBe('b');
});

test('printing a request or a token shows neither the token nor the URL', () => {
    const token = jwt('{}');
    const held = idToken({ GITLAB_CI: 'true', T: token }, { variable: 'T' });
    expect(held).toBeInstanceOf(Secret);
    const asking = asked();
    const shown = `${(held as Secret).toString()} ${JSON.stringify(held)} ${asking.request.url.toString()} ${JSON.stringify(asking.request)}`;
    expect(shown).not.toContain(token);
    expect(shown).not.toContain(REQUEST_TOKEN);
    expect(shown).not.toContain('idtoken');
    expect(asking.ci).toBe('github_actions');
});

test('the flow asks once and is done with the token', () => {
    const token = jwt('{"aud":"a"}');
    const asking = asked();
    expect(asking.start()).toBe(asking.request);
    const step = asking.answer({
        status: 200,
        headers: [],
        body: JSON.stringify({ value: token }),
    });
    expect(step.act).toBe('done');
    expect(step.act === 'done' ? step.found.expose() : undefined).toBe(token);
    expect(step.act === 'done' ? step.found.toString() : undefined).toBe(
        "[REDACTED:the run's ID token]",
    );
    const bytes = asking.read({
        status: 200,
        headers: [],
        body: new TextEncoder().encode(JSON.stringify({ value: token })),
    });
    expect(bytes.expose()).toBe(token);
    expect(() => asking.read({ status: 200, headers: [], body: new Uint8Array([0xff]) })).toThrow(
        IdTokenError,
    );
});

test('an answer whose token is empty or no text holds no token', () => {
    // Of two tokens under one name another reader may hand on the first.
    const twice = '{"value":"a.b.c","value":"a.b.c"}';
    for (const body of ['{"value":""}', '{"value":1}', '{}', twice]) {
        let thrown: unknown;
        try {
            asked().read({ status: 200, headers: [], body });
        } catch (error) {
            thrown = error;
        }
        expect((thrown as IdTokenError).kind, body).toBe('unanswered');
    }
});

test('an answer too long names the limit that held, and none where it names none', () => {
    const refused = (mostBytes?: number): IdTokenError => {
        try {
            asked().read({
                status: 200,
                headers: [],
                body: null,
                ...(mostBytes === undefined ? {} : { mostBytes }),
            });
        } catch (error) {
            return error as IdTokenError;
        }
        throw new Error('read');
    };
    expect(refused(1)).toMatchObject({
        kind: 'too_long',
        mostBytes: 1,
        message:
            'GitHub Actions answered the request for an ID token with more than is read, which is 1 byte (200)',
    });
    expect(refused().mostBytes).toBeUndefined();
    expect(refused().message).toBe(
        'GitHub Actions answered the request for an ID token with more than is read (200)',
    );
});

test('a refusal that said nothing is said without a colon', () => {
    let thrown: unknown;
    try {
        asked().read({ status: 403, headers: [], body: '' });
    } catch (error) {
        thrown = error;
    }
    expect(thrown).toBeInstanceOf(IdTokenError);
    expect((thrown as IdTokenError).answered).toBe('');
    expect((thrown as IdTokenError).message).toBe(
        'GitHub Actions refused the request for an ID token (403)',
    );
});

test('a refusal keeps its status and what was said, withheld', () => {
    const token = ['ghp', '_0123456789abcdef', 'ABCDEF0123456789abcd'].join('');
    const thrown = (() => {
        try {
            asked().read({
                status: 401,
                headers: [],
                body: `{"message":"Bad credentials","token":"${token}"}`,
            });
        } catch (error) {
            return error as IdTokenError;
        }
        return undefined;
    })();
    expect(thrown?.kind).toBe('refused');
    expect(thrown?.status).toBe(401);
    expect(thrown?.answered).not.toContain(token);
    expect(
        thrown?.message.startsWith('GitHub Actions refused the request for an ID token (401): '),
    ).toBe(true);
    expect(thrown?.cause).toBeDefined();
});

test('nothing answering is unreachable', () => {
    const error = unreachable(
        new HttpError('unconnected', SecretText.of('https://t.example'), 'down'),
    );
    expect([error.kind, error.ci, error.status]).toEqual(['unreachable', undefined, undefined]);
    expect(error.message.startsWith('the request for an ID token went unanswered: ')).toBe(true);
    expect(new IdTokenError('unreachable').message).toBe(
        'the request for an ID token went unanswered',
    );
    const named = asked().unanswered(
        new HttpError('unconnected', SecretText.of('https://t.example'), 'down'),
    );
    expect([named.kind, named.ci]).toEqual(['unreachable', 'github_actions']);
    expect(named.cause).toBeInstanceOf(HttpError);
});

test('each refusal is said and explained as the crate says it', () => {
    const { NO_TOKEN: code } = codes('https://acme.example/errors', {
        NO_TOKEN: { code: 'ACME-1', status: 500, title: 'No token', docs: 'Ask again.' },
    });
    const cases: readonly (readonly [IdTokenKind, Ci | undefined, string, string])[] = [
        [
            'no_ci',
            undefined,
            'no CI known here runs this job, so it has no ID token',
            'Run the job on a CI',
        ],
        [
            'unsupported',
            'jenkins',
            'Jenkins hands a job no ID token in a way read here; name the variable that holds one',
            'Run the job on a CI',
        ],
        [
            'unnamed',
            'gitlab_ci',
            "GitLab CI holds an ID token in the variable the job's id_tokens names; name that variable",
            'Give the job',
        ],
        [
            'unnamed',
            'azure_pipelines',
            'Azure Pipelines makes an ID token for a service connection; name it, or run the step in a task that sets AZURESUBSCRIPTION_SERVICE_CONNECTION_ID',
            'Give the job',
        ],
        ['not_set', 'circleci', 'CircleCI set no variable that holds the ID token', 'Give the job'],
        [
            'not_granted',
            'github_actions',
            'GitHub Actions hands this job no ACTIONS_ID_TOKEN_REQUEST_URL and ACTIONS_ID_TOKEN_REQUEST_TOKEN; give the job write access to id-token in its permissions',
            'Give the job',
        ],
        [
            'not_granted',
            'azure_pipelines',
            "Azure Pipelines hands this step no SYSTEM_OIDCREQUESTURI and SYSTEM_ACCESSTOKEN; map System.AccessToken into the step's environment",
            'Give the job',
        ],
        [
            'bad_token',
            'azure_pipelines',
            'the credential is empty, or holds a character its header cannot carry as it is written, so no ID token is asked of Azure Pipelines',
            'Give it as it was issued',
        ],
        [
            'address',
            'github_actions',
            'GitHub Actions names an address for ID tokens that is refused',
            'Run the job where',
        ],
        ['refused', undefined, 'the CI refused the request for an ID token', 'Ask again'],
        [
            'too_long',
            'github_actions',
            'GitHub Actions answered the request for an ID token with more than is read',
            'Ask again',
        ],
        [
            'unanswered',
            'azure_pipelines',
            'Azure Pipelines answered the request for an ID token with no token',
            'Ask again',
        ],
        [
            'unreadable',
            'gitlab_ci',
            'the ID token from GitLab CI is no JWT of at most 16384 bytes',
            'Ask again',
        ],
        [
            'audience',
            'circleci',
            'the ID token from CircleCI is not meant for the audience asked',
            'Ask for the audience',
        ],
        ['unreachable', undefined, 'the request for an ID token went unanswered', 'Ask again'],
    ];
    expect([...new Set(cases.map(([kind]) => kind))]).toEqual(ID_TOKEN_KINDS);
    for (const [kind, ci, says, todo] of cases) {
        const error = new IdTokenError(kind, ci);
        expect([error.kind, error.name, error.message]).toEqual([kind, 'IdTokenError', says]);
        expect(error.fault).toBeUndefined();
        const problem = error.explain(code);
        // A request token is refused as every package refuses a credential.
        const [what, means] =
            kind === 'bad_token'
                ? Credential.EXPLAINED
                : [
                      "The run's ID token could not be had.",
                      'Nothing that takes the token is reached without it.',
                  ];
        expect(problem.what).toBe(what);
        expect(problem.means).toBe(means);
        expect(problem.todo.startsWith(todo)).toBe(true);
        expect(problem.detail).toBe(says);
    }
});

test('a request token a header cannot carry as it is is refused before it is asked with', () => {
    const kind = (run: () => unknown) => {
        try {
            run();
        } catch (error) {
            return (error as IdTokenError).kind;
        }
        return undefined;
    };
    for (const token of ['t\n', 't\r\nX-Other: 1', ' t', 't ', 't\u00f6', '']) {
        const github = () =>
            idToken({
                GITHUB_ACTIONS: 'true',
                ACTIONS_ID_TOKEN_REQUEST_URL: 'https://token.example/idtoken',
                ACTIONS_ID_TOKEN_REQUEST_TOKEN: token,
            });
        const azure = () =>
            idToken({
                TF_BUILD: 'True',
                SYSTEM_OIDCREQUESTURI: 'https://dev.example/acme/_apis/oidctoken',
                SYSTEM_ACCESSTOKEN: token,
                AZURESUBSCRIPTION_SERVICE_CONNECTION_ID: 'c',
            });
        const held = () =>
            Asking.github(Secret.of('https://token.example/idtoken'), Secret.of(token));
        expect([kind(github), kind(azure), kind(held)]).toEqual(
            token === '' ? ['not_granted', 'not_granted', 'bad_token'] : Array(3).fill('bad_token'),
        );
    }
    // An address that may not be asked is the caller's own text and no secret, so it is refused first.
    const both = () =>
        idToken({
            GITHUB_ACTIONS: 'true',
            ACTIONS_ID_TOKEN_REQUEST_URL: 'http://token.example/idtoken',
            ACTIONS_ID_TOKEN_REQUEST_TOKEN: 't\n',
        });
    expect(kind(both)).toBe('address');
});

test('an address refused says what is wrong with it, and shows none of it', () => {
    const cases: readonly (readonly [string, BaseFault, string])[] = [
        ['not a url', 'character', 'the URL holds a character a URL writes encoded'],
        [
            'http://token.example/idtoken',
            'plain',
            'the URL is plain http to a host it may not be sent to',
        ],
        ['https://user:pass@token.example/', 'login', 'the URL has a login in it'],
        ['https://token.example/idtoken#part', 'fragment', 'the URL has a fragment'],
    ];
    for (const [url, fault, says] of cases) {
        const named = {
            GITHUB_ACTIONS: 'true',
            ACTIONS_ID_TOKEN_REQUEST_URL: url,
            ACTIONS_ID_TOKEN_REQUEST_TOKEN: 't',
        };
        expect(() => idToken(named), url).toThrow(
            expect.objectContaining({
                name: 'IdTokenError',
                kind: 'address',
                ci: 'github_actions',
                fault,
                status: undefined,
                message: `GitHub Actions names an address for ID tokens that is refused: ${says}`,
            }),
        );
    }
});

/** The URL `asked` is sent to as its text shows it, each secret in it by its name. */
function urlOf(asked: ReturnType<typeof idToken>): string {
    return asked instanceof Asking ? String(asked.request.url) : 'no request';
}

test('each secret of a request is shown by the name it was read from', () => {
    const github = idToken(
        {
            GITHUB_ACTIONS: 'true',
            ACTIONS_ID_TOKEN_REQUEST_URL: 'https://token.example/idtoken?api-version=2.0',
            ACTIONS_ID_TOKEN_REQUEST_TOKEN: REQUEST_TOKEN,
        },
        { audience: 'sts.example' },
    );
    expect(urlOf(github)).toBe('[REDACTED:ACTIONS_ID_TOKEN_REQUEST_URL]&audience=sts.example');
    const shown = inspect(github, { depth: 9 });
    expect(shown).toContain('[REDACTED:ACTIONS_ID_TOKEN_REQUEST_TOKEN]');
    expect(shown).not.toContain(REQUEST_TOKEN);
    const azure = idToken({
        TF_BUILD: 'True',
        SYSTEM_OIDCREQUESTURI: 'https://dev.example/acme/_apis/oidctoken',
        SYSTEM_ACCESSTOKEN: 'an-invented-access-token',
        AZURESUBSCRIPTION_SERVICE_CONNECTION_ID: 'conn',
    });
    const said = inspect(azure, { depth: 9 });
    expect(urlOf(azure)).toContain('[REDACTED:SYSTEM_OIDCREQUESTURI]?');
    expect(said).toContain('[REDACTED:SYSTEM_ACCESSTOKEN]');
    expect(said).not.toContain('an-invented-access-token');
});

test('an endpoint read from a bound secret holds its request to the secret’s hosts', () => {
    const url = Secret.named('STORED_URL', 'https://token.example/idtoken');
    const token = Secret.named('STORED_TOKEN', REQUEST_TOKEN);
    const asking = Asking.github(url.onlyTo(['token.example']), token, { audience: 'a' });
    expect(asking.request.url.bound()?.hosts().map(String)).toEqual(['token.example']);
    expect(Asking.github(url, token).request.url.bound()).toBeUndefined();
});

test('github is asked with a URL and a token the caller holds', () => {
    const url = Secret.named('STORED_URL', 'https://token.example/idtoken');
    const token = Secret.named('STORED_TOKEN', REQUEST_TOKEN);
    const asking = Asking.github(url, token, { audience: 'a b' });
    expect(asking.ci).toBe('github_actions');
    expect(asking.request.url.expose()).toBe('https://token.example/idtoken?audience=a%20b');
    const shown = inspect(asking, { depth: 9 });
    expect(String(asking.request.url)).toBe('[REDACTED:STORED_URL]?audience=a%20b');
    expect(shown).toContain('[REDACTED:STORED_TOKEN]');
    expect(shown).not.toContain(REQUEST_TOKEN);
    expect(Asking.github(url, token).request.url.expose()).toBe('https://token.example/idtoken');
    for (const written of ['http://token.example/x', 'https://u:p@token.example/', 'no url']) {
        expect(() => Asking.github(Secret.of(written), token), written).toThrow(
            expect.objectContaining({ kind: 'address' }),
        );
    }
    expect(Asking.github(Secret.of('http://127.0.0.1:8080/x'), token).ci).toBe('github_actions');
});

test('a refusal carries the id and the arguments of what it says', () => {
    const down = new HttpError('unconnected', 'https://token.example/', 'down');
    expect(JSON.stringify(new IdTokenError('unreachable', undefined, down).said)).toBe(
        '{"id":"said.joined.because","arguments":{"what":{"id":"ci.id_token.unreachable","arguments":{}},"reason":{"id":"http.unanswered.unconnected","arguments":{"url":null,"reason":null}}}}',
    );
    expect(JSON.stringify(new IdTokenError('address', 'gitlab_ci').said)).toBe(
        '{"id":"ci.id_token.address","arguments":{"ci":"GitLab CI"}}',
    );
    expect(new IdTokenError('refused', 'gitlab_ci').message).toBe(
        'GitLab CI refused the request for an ID token',
    );
});
