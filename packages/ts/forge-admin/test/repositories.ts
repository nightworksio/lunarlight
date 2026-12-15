// The calls of an owner's repositories in an order, asked again by their validators, and their
// custom properties.

import {
    type Flow,
    type OwnedRepository,
    type Repository,
    Validators,
} from '../../forge/src/index.ts';
import type { Calls } from '../../forge/test/calls.ts';
import { relisted } from '../../forge/test/extra/core.ts';
import { restWritten } from '../../forge/test/rest.ts';
import { time } from '../../forge/test/item.ts';
import { fields, list, optional, text } from '../../tools/vectors.ts';
import {
    REPOSITORY_ORDERS,
    type RepositoryProperties,
    customProperties,
    ordered,
} from '../src/index.ts';
import { listed, named, written } from './shown.ts';

/** A repository, as `repositories` writes one, with its template, language and last push beside. */
function held(found: OwnedRepository): unknown {
    return {
        ...(restWritten(found) as object),
        template: found.template(),
        language: found.language() ?? null,
        pushed: time(found.pushed()),
    };
}

/** A repository's custom properties, as a vector writes them. */
function properties(found: RepositoryProperties): unknown {
    return {
        id: found.id(),
        name: found.name(),
        path: found.path(),
        properties: found.properties().map(([name, values]) => ({ name, values })),
    };
}

/** The validators of a page, as a case writes them. */
function validators(value: unknown): Validators {
    const { etag, last_modified } = fields(value, ['etag', 'last_modified']);
    const given = (one: unknown): string | undefined => (one === null ? undefined : optional(one));
    return new Validators(given(etag), given(last_modified));
}

/** The flow the call `name` makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    const {
        organization,
        user,
        subgroups,
        order,
        validators: pages,
    } = fields(value, ['organization', 'user', 'subgroups', 'order', 'validators']);
    const owner = named(asked, { organization, user });
    switch (name) {
        case 'ordered_repositories': {
            const all = owner.repositories();
            const which = subgroups === true ? all.withSubgroups() : all;
            const chosen = REPOSITORY_ORDERS.find((one) => one === text(order));
            if (chosen === undefined) {
                throw new TypeError('no such order');
            }
            return listed(ordered(which, chosen), held);
        }
        case 'custom_properties':
            return listed(customProperties(owner), properties);
        default:
            return relisted(owner.repositories().relisted(list(pages).map(validators)), (one) =>
                one.path(),
            );
    }
}

/** The calls of an owner's repositories in an order, relisted, and their custom properties. */
export const repositories: Calls = {
    calls: ['ordered_repositories', 'custom_properties', 'relisted_repositories'],
    flow,
    written,
};
