// What the calls of this family find, written as `crates/lunarlight-forge/tests/vectors/admin.rs`
// writes them: each flow's found wrapped in a `Shown`, which holds how it is written, so the core's
// runner hands it back to this package's `written` alone.

import {
    type Account,
    type Flow,
    type Installation,
    type Listed,
    type Owner,
    type Repository,
} from '../../forge/src/index.ts';
import { account, enterprise, time } from '../../forge/test/item.ts';
import { fields, optional } from '../../tools/vectors.ts';

/** What a flow of this family found, with how a vector writes it. */
export class Shown {
    readonly write: () => unknown;

    constructor(write: () => unknown) {
        this.write = write;
    }
}

/** What `found` writes, where it is this family's. */
export function written(found: unknown): unknown {
    return found instanceof Shown ? found.write() : undefined;
}

/** `flow`, what it finds written by `write`. */
export function shown<F>(flow: Flow<F>, write: (found: F) => unknown): Flow<unknown> {
    return {
        start: () => flow.start(),
        answer: (response) => {
            const step = flow.answer(response);
            return step.act === 'done'
                ? { act: 'done', found: new Shown(() => write(step.found)) }
                : step;
        },
    };
}

/** A flow that reads one item, written by `key`, or `null` where there is none. */
export function got<T>(flow: Flow<T | undefined>, key: (item: T) => unknown): Flow<unknown> {
    return shown(flow, (found) => (found === undefined ? null : key(found)));
}

/** A listing, each item written by `key`, and each `null` where there is none. */
export function listed<T>(
    flow: Flow<Listed<T> | undefined>,
    key: (item: T) => unknown,
): Flow<unknown> {
    return shown(flow, (found) => ({
        found: found?.items().map(key) ?? null,
        whole: found?.whole() ?? null,
    }));
}

/**
 * The owner `value` names, `{ "organization" }` or `{ "user" }`, or nothing where it names none.
 */
export function ownerOf(asked: Repository, value: unknown): Owner | undefined {
    const { organization, user } = fields(value);
    const [org, named] = [optional(organization), optional(user)];
    if (org !== undefined) {
        return asked.api().organization(org);
    }
    return named === undefined ? undefined : asked.api().user(named);
}

/** The owner `value` names, which it must. */
export function named(asked: Repository, value: unknown): Owner {
    const owner = ownerOf(asked, value);
    if (owner === undefined) {
        throw new TypeError('the call names no owner');
    }
    return owner;
}

/** Each permission, by name, as a vector writes them: an object of each level by its name. */
export function levels(permissions: readonly (readonly [string, string])[]): unknown {
    return Object.fromEntries(permissions);
}

/** An installation, as a vector writes one. */
export function installation(found: Installation): unknown {
    return {
        id: found.id(),
        app: found.app() ?? null,
        slug: found.slug() ?? null,
        client_id: found.clientId() ?? null,
        account: account(found.account()),
        enterprise: enterprise(found.enterprise()),
        target: found.target() ?? null,
        selection: found.selection() ?? null,
        permissions: levels(found.permissions()),
        suspended: time(found.suspended()),
    };
}

/** A member of a team, as a vector writes an account. */
export function member(found: Account): unknown {
    return account(found);
}
