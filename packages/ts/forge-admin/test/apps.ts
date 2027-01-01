// The calls of an app's installations, an app by its slug, a GitLab namespace's kind, and a group by
// its path.

import type { Flow, Repository } from '../../forge/src/index.ts';
import type { Calls } from '../../forge/test/calls.ts';
import { text } from '../../tools/vectors.ts';
import {
    type AppInfo,
    app,
    group,
    installations,
    namespace,
    userInstallations,
} from '../src/index.ts';
import { got, installation, levels, listed, named, written } from './shown.ts';

/** An app, as a vector writes one. */
function appWritten(found: AppInfo): unknown {
    return {
        id: found.id(),
        slug: found.slug(),
        client_id: found.clientId() ?? null,
        name: found.name(),
        permissions: levels(found.permissions()),
    };
}

/** The flow the call `name` makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    const api = asked.api();
    switch (name) {
        case 'installations':
            return listed(installations(named(asked, value)), installation);
        case 'user_installations':
            return listed(userInstallations(api), installation);
        case 'app_by_slug':
            return got(app(api, text(value)), appWritten);
        case 'group':
            return got(group(api, text(value)), (found) => ({ ...found, url: found.url ?? null }));
        default:
            return got(namespace(api, text(value)), (kind) => kind);
    }
}

/** The calls of an app's installations, an app by its slug, a namespace's kind, and a group. */
export const apps: Calls = {
    calls: ['installations', 'user_installations', 'app_by_slug', 'namespace', 'group'],
    flow,
    written,
};
