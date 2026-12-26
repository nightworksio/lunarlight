import { describe, expect, test } from 'vitest';

import { kindOf } from '../../forge/test/thrown.ts';
import {
    CreateEvent,
    Delivery,
    type Event,
    InstallationRepositoriesEvent,
    PackageEvent,
    RepositoryEvent,
} from '../src/index.ts';

/** The event `forge` names `name`, read from `body`. */
function read(forge: 'github' | 'forgejo', name: string, body: object): Event | undefined {
    const header = forge === 'github' ? 'X-GitHub-Event' : 'X-Forgejo-Event';
    return Delivery.fromHeaders([[header, name]]).read(JSON.stringify(body));
}

const REPOSITORY = { id: 7, full_name: 'acme/app', private: false };

describe('a reference made', () => {
    test.each<
        readonly ['github' | 'forgejo', string, string, string | undefined, string | undefined]
    >([
        ['github', 'v1.0.0', 'tag', undefined, 'v1.0.0'],
        ['forgejo', 'refs/tags/v1.0.0', 'tag', undefined, 'v1.0.0'],
        ['github', 'feature/x', 'branch', 'feature/x', undefined],
        ['forgejo', 'refs/heads/feature/x', 'branch', 'feature/x', undefined],
        ['github', 'refs/tags/x', 'branch', 'refs/tags/x', undefined],
        ['github', 'refs/heads/x', 'tag', undefined, 'refs/heads/x'],
        ['github', 'main', 'repository', undefined, undefined],
    ])('is named by %s as %s of a %s', (forge, ref, said, branch, tag) => {
        const event = read(forge, 'create', { ref, ref_type: said, repository: REPOSITORY });
        expect(event).toBeInstanceOf(CreateEvent);
        const made = event as CreateEvent;
        expect([made.branch(), made.tag(), made.said()]).toEqual([branch, tag, said]);
        expect([made.repository(), made.source().id]).toEqual(['acme/app', 7]);
    });
});

describe("a package's version", () => {
    const written = {
        name: 'app',
        package_type: 'container',
        package_version: { version: 'sha256:abc' },
        html_url: 'https://h/app',
    };

    test.each(['package', 'registry_package'])('is read under the name %s', (name) => {
        const body = { action: 'published', [name]: written, repository: REPOSITORY };
        const event = read('github', name, body) as PackageEvent;
        expect(event).toBeInstanceOf(PackageEvent);
        expect([event.name(), event.kind(), event.version(), event.url()]).toEqual([
            'app',
            'container',
            'sha256:abc',
            'https://h/app',
        ]);
        expect([event.said(), event.source()?.id]).toEqual(['published', 7]);
    });

    test('may be linked to no repository, and name no version', () => {
        const bare = { name: 'app', package_type: 'npm', package_version: null };
        const event = read('github', 'package', { action: 'updated', package: bare });
        const updated = event as PackageEvent;
        expect([updated.source(), updated.version(), updated.url()]).toEqual([
            undefined,
            undefined,
            undefined,
        ]);
        expect(kindOf(() => read('github', 'package', { action: 'published' }))).toBe('malformed');
    });

    test('names its repository in the package on Forgejo', () => {
        const held = {
            type: 'cargo',
            name: 'app',
            version: '0.1.0',
            html_url: 'https://c/app',
            repository: REPOSITORY,
        };
        const body = { action: 'created', repository: null, package: held };
        const event = read('forgejo', 'package', body) as PackageEvent;
        expect([event.name(), event.kind(), event.version(), event.url(), event.said()]).toEqual([
            'app',
            'cargo',
            '0.1.0',
            'https://c/app',
            'created',
        ]);
        expect(event.source()?.visibility).toBe('public');
    });
});

test('a repository is read as it is after the event', () => {
    const body = { action: 'renamed', repository: { ...REPOSITORY, full_name: 'acme/new' } };
    const event = read('forgejo', 'repository', body) as RepositoryEvent;
    expect(event).toBeInstanceOf(RepositoryEvent);
    expect([event.repository(), event.source().id, event.said()]).toEqual([
        'acme/new',
        7,
        'renamed',
    ]);
});

test('an installation names the repositories it was given and lost', () => {
    const body = {
        action: 'added',
        installation: { id: 4, account: { login: 'acme' } },
        repositories_added: [REPOSITORY],
        repositories_removed: [{ id: 8, full_name: 'acme/old' }],
    };
    const event = read('github', 'installation_repositories', body);
    expect(event).toBeInstanceOf(InstallationRepositoriesEvent);
    const given = event as InstallationRepositoriesEvent;
    expect([given.installation().id(), given.installation().account()?.login()]).toEqual([
        4,
        'acme',
    ]);
    expect(given.said()).toBe('added');
    expect(given.added().map((one) => one.path)).toEqual(['acme/app']);
    expect(given.removed().map((one) => one.path)).toEqual(['acme/old']);
    const bare = read('github', 'installation_repositories', {
        action: 'removed',
        installation: { id: 4 },
    }) as InstallationRepositoriesEvent;
    expect([bare.added(), bare.removed()]).toEqual([[], []]);
});
