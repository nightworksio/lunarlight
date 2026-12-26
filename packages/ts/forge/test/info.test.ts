import type { Node } from '@nightworksio/lunarlight-json';
import { describe, expect, test } from 'vitest';

import type { Forge, RepositoryInfo } from '../src/index.ts';
import { hubInfo, infoAt, labInfo } from '../src/info.ts';
import { root } from '../src/read.ts';
import { kindOf } from './thrown.ts';

/** What `written` is, as an answer's JSON holds it. */
function node(written: unknown): Node {
    return root(JSON.stringify(written));
}

/** The repository GitHub or Forgejo describes by `written` past its path. */
function hub(forge: Forge, written: object): RepositoryInfo {
    return hubInfo(forge, node({ full_name: 'acme/app', ...written }));
}

describe('a repository described beside something else', () => {
    test('is read as GitHub describes it', () => {
        const written = {
            id: 7,
            html_url: 'https://h/acme/app',
            visibility: 'internal',
            private: false,
            topics: ['cli', 'rust'],
            custom_properties: { team: 'core', langs: ['rust', 'ts'], unset: null },
            archived: true,
            fork: false,
            is_template: true,
            template: false,
            language: 'Rust',
        };
        expect(hub('github', written)).toEqual({
            id: 7,
            path: 'acme/app',
            name: 'app',
            title: 'app',
            url: 'https://h/acme/app',
            visibility: 'internal',
            topics: ['cli', 'rust'],
            properties: [
                ['langs', ['rust', 'ts']],
                ['team', ['core']],
            ],
            archived: true,
            fork: false,
            template: true,
            language: 'Rust',
        });
    });

    test('leaves unsaid what the forge does not say', () => {
        const unsaid = {
            id: undefined,
            url: undefined,
            visibility: undefined,
            topics: undefined,
            properties: undefined,
            archived: undefined,
            fork: undefined,
            template: undefined,
            language: undefined,
        };
        expect(hub('github', { language: '' })).toEqual({
            ...unsaid,
            path: 'acme/app',
            name: 'app',
            title: 'app',
        });
        expect(infoAt('app')).toEqual({ ...unsaid, path: 'app', name: 'app', title: 'app' });
    });

    test.each<readonly [Forge, object, RepositoryInfo['visibility']]>([
        ['github', { visibility: 'limited', private: false }, 'private'],
        ['github', { private: false }, 'public'],
        ['github', { private: true }, 'private'],
        ['github', { internal: true }, undefined],
        ['forgejo', { visibility: 'public', private: true }, 'private'],
        ['forgejo', { private: false, internal: true }, 'internal'],
        ['forgejo', { private: false, internal: false }, 'public'],
        ['forgejo', { visibility: 'public' }, undefined],
    ])('says who may see it as %s does of %j', (forge, written, seen) => {
        expect(hub(forge, written).visibility).toBe(seen);
    });

    test('is a template by the name each forge gives that', () => {
        expect(hub('forgejo', { template: true }).template).toBe(true);
        expect(hub('github', { is_template: false, template: true }).template).toBe(false);
    });

    test('keeps the last of a property written twice, having read each', () => {
        const twice = (first: string) =>
            hubInfo(
                'github',
                root(`{"full_name":"acme/app","custom_properties":{"a":${first},"b":"y","a":"z"}}`),
            );
        expect(twice('"x"').properties).toEqual([
            ['a', ['z']],
            ['b', ['y']],
        ]);
        expect(kindOf(() => twice('1'))).toBe('malformed');
        expect(kindOf(() => hub('github', { custom_properties: ['a'] }))).toBe('malformed');
        expect(hub('github', { custom_properties: {} }).properties).toEqual([]);
    });

    test('is read as GitLab describes a project', () => {
        const project = {
            id: 9,
            name: 'My App',
            path_with_namespace: 'group/sub/app',
            web_url: 'https://l/app',
        };
        expect(labInfo(node(project))).toEqual(
            infoAt('group/sub/app', { id: 9, title: 'My App', url: 'https://l/app' }),
        );
        expect(labInfo(node(project)).name).toBe('app');
        const seen = (level: number) =>
            labInfo(node({ ...project, visibility_level: level })).visibility;
        expect([seen(0), seen(10), seen(15), seen(20)]).toEqual([
            'private',
            'internal',
            'private',
            'public',
        ]);
    });
});
