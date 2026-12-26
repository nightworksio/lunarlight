import { describe, expect, test } from 'vitest';

import { type Forge, apiOf, containerRegistryOf, forgeOf, isServer } from '../src/index.ts';
import { kindOf } from './thrown.ts';

describe("a forge's host", () => {
    test.each<readonly [Forge, string, boolean, string | undefined]>([
        ['github', 'https://api.github.com/', false, 'ghcr.io'],
        ['github', 'https://api.Acme.ghe.com', false, 'containers.acme.ghe.com'],
        ['github', 'https://ghe.example/api/v3', true, 'containers.ghe.example'],
        ['github', 'https://api.ghe.com', true, 'containers.api.ghe.com'],
        ['github', 'https://www.acme.ghe.com', true, 'containers.www.acme.ghe.com'],
        ['github', 'ghe.example', false, undefined],
        ['gitlab', 'https://gitlab.com/api/v4', false, 'registry.gitlab.com'],
        ['gitlab', 'https://git.example/api/v4', true, undefined],
        ['forgejo', 'https://codeberg.org/api/v1', false, 'codeberg.org'],
        ['forgejo', 'http://git.example:3000/api/v1', true, 'git.example:3000'],
        ['forgejo', 'https://api.acme.ghe.com/api/v1', true, 'api.acme.ghe.com'],
    ])('places %s at %s', (forge, api, server, registry) => {
        expect(isServer(forge, api)).toBe(server);
        expect(containerRegistryOf(forge, api)).toBe(registry);
    });

    test('names its forge and its API', () => {
        expect(forgeOf('GitHub.com:443')).toBe('github');
        expect(forgeOf('acme.ghe.com')).toBe('github');
        expect(forgeOf('.ghe.com')).toBeUndefined();
        expect(forgeOf('codeberg.org')).toBe('forgejo');
        expect(forgeOf('https://github.com')).toBeUndefined();
        expect(apiOf('gitlab', 'gitlab.com')).toBe('https://gitlab.com/api/v4');
        expect(apiOf('github', 'acme.ghe.com')).toBe('https://api.acme.ghe.com');
        expect(apiOf('github', 'ghe.example')).toBe('https://ghe.example/api/v3');
        expect(apiOf('forgejo', 'git.example:3000')).toBe('https://git.example:3000/api/v1');
        expect(kindOf(() => apiOf('gitlab', 'git.example/acme'))).toBe('bad_url');
    });
});
