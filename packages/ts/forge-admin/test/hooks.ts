// The calls of webhooks and GitLab's integrations.

import type { Flow, Repository } from '../../forge/src/index.ts';
import type { Calls } from '../../forge/test/calls.ts';
import { fields, list, number, text } from '../../tools/vectors.ts';
import {
    HOOK_EVENTS,
    type Hook,
    type HookConfig,
    type HookEvent,
    type Integration,
    NewHook,
    createHook,
    hookConfig,
    hooks,
    integrations,
} from '../src/index.ts';
import { Secret } from '../../secret/src/index.ts';
import { got, listed, ownerOf, shown, written } from './shown.ts';

/** A hook, as a vector writes one, where it delivers in full. */
function hook(found: Hook): unknown {
    return {
        id: found.id(),
        url: found.url()?.expose() ?? null,
        events: found.events(),
        active: found.active() ?? null,
        masked: found.masked(),
        kind: found.kind() ?? null,
        matrix: found.matrix() ?? null,
    };
}

/** An integration, as a vector writes one. */
function integration(found: Integration): unknown {
    return {
        id: found.id() ?? null,
        slug: found.slug(),
        title: found.title(),
        active: found.active(),
        events: found.events(),
    };
}

/** A hook's configuration, as a vector writes one. */
function config(found: HookConfig): unknown {
    return { url: found.url()?.expose() ?? null, content_type: found.contentType() ?? null };
}

/** The event of `HookEvent` named `name`. */
function event(name: unknown): HookEvent {
    const found = HOOK_EVENTS.find((one) => one === text(name));
    if (found === undefined) {
        throw new TypeError('no such hook event');
    }
    return found;
}

/** The flow the call `name` makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    switch (name) {
        case 'hooks':
            return listed(hooks(ownerOf(asked, value) ?? asked), hook);
        case 'integrations':
            return listed(integrations(asked), integration);
        case 'hook_config':
            return got(hookConfig(asked, number(value)), config);
        default: {
            const { url, secret, events } = fields(value, ['url', 'secret', 'events']);
            const made = new NewHook(text(url), Secret.of(text(secret)), list(events).map(event));
            return shown(createHook(asked, made), hook);
        }
    }
}

/** The calls of webhooks and integrations. */
export const hookCalls: Calls = {
    calls: ['hooks', 'integrations', 'hook_config', 'create_hook'],
    flow,
    written,
};
