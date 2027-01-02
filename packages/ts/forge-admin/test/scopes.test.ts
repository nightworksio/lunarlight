// A token's scopes, read as the Rust crate reads them: these hold each rule here, where the shared
// vectors hold the two to one answer.
import { describe, expect, test } from 'vitest';

import { Api, type HttpResponse } from '../../forge/src/index.ts';
import { kindOf, refused } from '../../forge/test/thrown.ts';
import { TokenScopes, tokenScopes } from '../src/index.ts';

/** The scopes GitHub's header written as each of `written` names. */
function named(...written: string[]): readonly string[] | undefined {
    return TokenScopes.ofGithub(written.map((value) => ['x-oauth-scopes', value])).told();
}

/** What `api`'s token reads of its scopes in the one answer. */
function read(api: Api, status: number, headers: HttpResponse['headers'] = []): unknown {
    const flow = tokenScopes(api);
    flow.start();
    const step = flow.answer({ status, headers, body: '{}' });
    return step.act === 'done' ? step.found.told() : step;
}

describe("a token's scopes", () => {
    test("are GitHub's header's, sent once or twice", () => {
        expect(named('repo, user')).toEqual(['repo', 'user']);
        expect(named(' repo\t')).toEqual(['repo']);
        expect(named('')).toEqual([]);
        expect(named(' \t')).toEqual([]);
        expect(named()).toBeUndefined();
        expect(named('read:user', 'repo')).toEqual(['read:user', 'repo']);
    });

    test('are refused where the header is no list of them', () => {
        for (const written of [
            'repo,,user',
            'repo,',
            ',repo',
            'repo user',
            '"repo"',
            're\\po',
            'r\u{e9}po',
            're\tpo',
        ]) {
            const error = refused(() => named(written));
            expect([error.kind, error.detail], written).toEqual(['malformed', 'X-OAuth-Scopes']);
            expect(error.message).not.toContain('po');
        }
        expect(kindOf(() => named('', 'repo'))).toBe('malformed');
    });

    test('hold each character of ASCII that OAuth takes, and no other', () => {
        for (let code = 0; code < 128; code++) {
            const character = String.fromCharCode(code);
            const written = `r${character}o`;
            const taken = code > 0x20 && code < 0x7f && character !== '"' && character !== '\\';
            if (taken) {
                // A `,` is between two of them.
                expect(named(written), written).toEqual(written.split(','));
            } else {
                expect(
                    kindOf(() => named(written)),
                    String(code),
                ).toBe('malformed');
            }
        }
    });

    test('are untold of a token that is no account, and refused with one that is refused', () => {
        const github = Api.github();
        expect(read(github, 200)).toBeUndefined();
        expect(read(github, 403)).toBeUndefined();
        expect(read(github, 403, [['X-OAuth-Scopes', 'repo']])).toEqual(['repo']);
        expect(read(Api.gitlab(), 404)).toBeUndefined();
        for (const [api, status, headers, kind] of [
            [github, 401, [], 'unauthorized'],
            [github, 403, [['x-ratelimit-remaining', '0']], 'rate_limited'],
            [github, 404, [], 'answered'],
            [github, 199, [], 'answered'],
            [github, 300, [], 'answered'],
            [Api.gitlab(), 403, [], 'forbidden'],
        ] as const) {
            expect(kindOf(() => read(api, status, headers))).toBe(kind);
        }
    });

    test('are found by any HTTP client, as every flow is run', async () => {
        const headers = [['X-OAuth-Scopes', 'repo']] as const;
        const found = await tokenScopes(Api.github()).run(() =>
            Promise.resolve({ status: 200, headers, body: '{}' }),
        );
        expect(found.told()).toEqual(['repo']);
    });

    test('are within those a caller takes only where they are told', () => {
        const taken = ['read:user', 'user:email'];
        expect(TokenScopes.of(['read:user']).within(taken)).toBe(true);
        expect(TokenScopes.of([]).within(taken)).toBe(true);
        expect(TokenScopes.of(['read:user', 'repo']).within(taken)).toBe(false);
        expect(TokenScopes.of(undefined).within(taken)).toBe(false);
    });
});
