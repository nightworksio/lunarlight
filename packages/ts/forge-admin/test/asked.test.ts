// What a forge's hook, its token's login and its scopes are read from, where another forge writes
// the same member of something else.
import { expect, test } from 'vitest';

import { Api, type HttpResponse } from '../../forge/src/index.ts';
import { driven } from '../../tools/flows.ts';
import { type Hook, hooks, login, tokenScopes } from '../src/index.ts';

const answered = (status: number, body: unknown): HttpResponse => ({
    status,
    // A `Link` that names no next ends a listing.
    headers: [['Link', '<https://forge.example/x>; rel="first"']],
    body: JSON.stringify(body),
});

/** The one hook of a repository of `api`, which writes it as `hook`. */
function read(api: Api, hook: object): Hook {
    const { came } = driven(hooks(api.repository('a/b')), [answered(200, [hook])].values());
    const [only] = (came as { found: { items(): readonly Hook[] } }).found.items();
    if (only === undefined) {
        throw new Error('no hook was read');
    }
    return only;
}

const HOOK = {
    id: 1,
    type: 'matrix',
    url: 'https://api.github.com/repos/a/b/hooks/1',
    config: {},
    metadata: { homeserver_url: 'https://matrix.example', room_id: '!r:matrix.example' },
};

test('a hook of GitHub is not the address nor the kind it names beside its config', () => {
    const [hub, own] = [read(Api.github(), HOOK), read(Api.codeberg(), HOOK)];
    expect([hub.url(), hub.kind(), hub.matrix()]).toEqual([undefined, undefined, undefined]);
    expect([own.url()?.expose(), own.kind()]).toEqual([HOOK.url, 'matrix']);
    expect(own.matrix()).toEqual({
        homeserver: 'https://matrix.example',
        room: '!r:matrix.example',
    });
});

test('only a hook of the kind of Matrix writes to a room', () => {
    expect(read(Api.codeberg(), { ...HOOK, type: 'slack' }).matrix()).toBeUndefined();
});

test('the question whom a token acts as may be asked again, as it changes nothing', () => {
    const { sent } = driven(login(Api.github()), [answered(403, {})].values());
    expect(sent.map(({ method, repeatable }) => [method, repeatable])).toEqual([
        ['GET', false],
        ['POST', true],
    ]);
});

test('scopes are read of every answer that succeeds', () => {
    const scopes = (status: number): unknown => {
        const flow = tokenScopes(Api.github());
        flow.start();
        const step = flow.answer({
            ...answered(status, {}),
            headers: [['X-OAuth-Scopes', 'repo']],
        });
        return step.act === 'done' ? step.found.told() : step;
    };
    expect([scopes(200), scopes(299)]).toEqual([['repo'], ['repo']]);
    expect(() => scopes(300)).toThrow();
    expect(() => scopes(199)).toThrow();
});
