import { run } from '../../http/src/index.ts';
import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

import { Api, type Flow, ForgeError } from '../../forge/src/index.ts';
import { Secret } from '../../secret/src/index.ts';
import {
    NewHook,
    createHook,
    hookConfig,
    hooks,
    ownAccess,
    permission,
    putSecret,
    secretKey,
    teams,
} from '../src/index.ts';

/** What `flow` finds in the one answer `body`. */
function answered<T>(flow: Flow<T>, body: string): Promise<T> {
    return run(flow, () => Promise.resolve({ status: 200, headers: [], body }));
}

/** The kind of error `act` throws. */
function kindOf(act: () => unknown): string | undefined {
    try {
        act();
    } catch (error) {
        return error instanceof ForgeError ? error.kind : undefined;
    }
    return undefined;
}

describe('a flow of this family', () => {
    test('is run by any HTTP client, as the core runs its own', async () => {
        const api = Api.gitlab();
        const asked: string[] = [];
        const put = putSecret(api.repository('acme/app'), 'TOKEN', Secret.of('hush'));
        await put.run((request) => {
            asked.push(request.method);
            return Promise.resolve({
                status: asked.length === 1 ? 404 : 201,
                headers: [],
                body: '{}',
            });
        });
        expect(asked).toEqual(['PUT', 'POST']);
        const listed = await teams(Api.github().organization('acme')).run(() =>
            Promise.resolve({
                status: 200,
                headers: [],
                body: '[{"id": 1, "name": "A", "slug": "a"}]',
            }),
        );
        expect(listed?.items().map((team) => team.slug())).toEqual(['a']);
    });
});

describe("a repository's secret key", () => {
    test('is handed out as a copy: what a caller changes in it is not the key', async () => {
        const body = '{"key_id": "1", "key": "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8="}';
        const key = await answered(secretKey(Api.github().repository('acme/app')), body);
        key?.key().fill(9);
        expect(key?.key()[1]).toBe(1);
    });
});

describe('a hook made', () => {
    test('holds what it was made of, and nothing prints its secret', () => {
        const made = new NewHook('https://example.com/hook', Secret.of('hush'), ['push']);
        expect([made.url(), made.secret().expose(), made.events()]).toEqual([
            'https://example.com/hook',
            'hush',
            ['push'],
        ]);
        expect(JSON.stringify(made)).not.toContain('hush');
        expect(String(made.secret())).not.toContain('hush');
        expect(made.toJSON()).toEqual({ url: '24 bytes', secret: '[REDACTED]', events: ['push'] });
        expect(inspect(made, { depth: 9 })).toMatch(/^NewHook /);
        expect(inspect(made, { depth: 9 })).not.toMatch(/hush|example/);
    });

    test("is sent as each forge's own events", () => {
        const sent = (api: Api, events: Parameters<typeof made>[0]): unknown => {
            const request = createHook(api.repository('acme/app'), made(events)).start();
            const body = request.body;
            return body instanceof Secret
                ? (JSON.parse(body.expose()) as { events: unknown }).events
                : undefined;
        };
        const made = (events: ConstructorParameters<typeof NewHook>[2]): NewHook =>
            new NewHook('https://example.com/hook', Secret.of('hush'), events);
        expect(
            sent(Api.github(), ['pipeline', 'vulnerability', 'milestone', 'deployment']),
        ).toEqual([
            'workflow_run',
            'code_scanning_alert',
            'dependabot_alert',
            'secret_scanning_alert',
            'milestone',
            'deployment',
            'deployment_status',
        ]);
        expect(sent(Api.codeberg(), ['push', 'tag', 'release', 'merge_request', 'issue'])).toEqual([
            'push',
            'release',
            'pull_request',
            'issues',
        ]);
        expect(kindOf(() => sent(Api.github(), ['confidential_issue']))).toBe('unsupported');
        expect(kindOf(() => sent(Api.codeberg(), ['milestone']))).toBe('unsupported');
    });
});

describe("a role's name", () => {
    test('is read into its level in any case, and one not known into none', async () => {
        const levelOf = async (said: string): Promise<string | undefined> => {
            const read = permission(Api.codeberg().repository('acme/app'), 'octocat');
            const found = await read.run(() =>
                Promise.resolve({
                    status: 200,
                    headers: [],
                    body: JSON.stringify({ permission: said }),
                }),
            );
            return found?.level();
        };
        const said = [
            'Owner',
            'admin',
            'MAINTAIN',
            'write',
            'push',
            'triage',
            'read',
            'pull',
            'custom',
        ];
        const levels = await Promise.all(said.map(levelOf));
        expect(levels).toEqual([
            'admin',
            'admin',
            'maintain',
            'write',
            'write',
            'triage',
            'read',
            'read',
            'none',
        ]);
    });
});

describe('what a forge leaves out', () => {
    test('is read as nothing', async () => {
        const repository = (api: Api): ReturnType<Api['repository']> => api.repository('acme/app');
        const hub = await answered(hooks(repository(Api.github())), '[{"id": 1}]');
        expect(hub?.items().map((hook) => [hook.url(), hook.events(), hook.active()])).toEqual([
            [undefined, [], undefined],
        ]);
        const lab = await answered(hooks(repository(Api.gitlab())), '[{"id": 1}]');
        expect(lab?.items().map((hook) => [hook.url(), hook.active()])).toEqual([
            [undefined, undefined],
        ]);
        const room = '{"id": 1, "type": "matrix"}';
        const matrix = await answered(hooks(repository(Api.codeberg())), `[${room}]`);
        const [inRoom] = matrix?.items() ?? [];
        expect([inRoom?.kind(), inRoom?.matrix()]).toEqual(['matrix', undefined]);
        const config = await answered(hookConfig(repository(Api.github()), 1), '{}');
        expect([config?.url(), config?.contentType()]).toEqual([undefined, undefined]);
        expect(await answered(ownAccess(repository(Api.gitlab())), '{}')).toBe('none');
    });
});
