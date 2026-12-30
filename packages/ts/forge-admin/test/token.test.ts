import { run } from '../../http/src/index.ts';
import { describe, expect, test } from 'vitest';

import { Api, ForgeError } from '../../forge/src/index.ts';
import { type TokenInfo, tokenSelf } from '../src/index.ts';

/** What GitLab's token reads of itself in `body`. */
function read(body: unknown): Promise<TokenInfo | undefined> {
    const answer = { status: 200, headers: [], body: JSON.stringify(body) };
    return run(tokenSelf(Api.gitlab()), () => Promise.resolve(answer));
}

describe('a GitLab token that reads itself', () => {
    test('says whose it is, whether it is active and what its granular scopes reach', async () => {
        const found = await read({
            name: 'ci',
            user_id: 7,
            active: false,
            scopes: ['granular'],
            granular_scopes: [
                {
                    access: 'selected_memberships',
                    permissions: ['read_job'],
                    project_id: 6,
                    group_id: null,
                },
                { access: 'selected_memberships', permissions: [], project_id: null, group_id: 5 },
            ],
            expires_at: '2027-01-31',
        });
        expect(found?.name()).toBe('ci');
        expect(found?.userId()).toBe(7);
        expect(found?.active()).toBe(false);
        expect(found?.scopes()).toEqual(['granular']);
        expect(found?.granularScopes()).toEqual([
            {
                access: 'selected_memberships',
                permissions: ['read_job'],
                project: 6,
                group: undefined,
            },
            { access: 'selected_memberships', permissions: [], project: undefined, group: 5 },
        ]);
        expect(found?.expires()).toBe('2027-01-31');
    });

    test('says nothing GitLab did not', async () => {
        const found = await read({ name: 'ci', scopes: [], granular_scopes: null });
        expect(found?.userId()).toBeUndefined();
        expect(found?.active()).toBeUndefined();
        expect(found?.granularScopes()).toEqual([]);
        expect(found?.expires()).toBeUndefined();
    });

    test.each([
        { permissions: [] },
        { access: 'user' },
        { access: 'user', permissions: [], project_id: -1 },
        { access: 'user', permissions: [], group_id: 'five' },
    ])('is refused for the granular scope %j', async (scope) => {
        const refused = await read({ name: 'ci', scopes: [], granular_scopes: [scope] }).catch(
            (error: unknown) => error,
        );
        expect(refused).toBeInstanceOf(ForgeError);
        expect((refused as ForgeError).kind).toBe('malformed');
    });
});
