// How the vectors of `vectors/forge/` write a time, an account, someone git recorded, and which
// items a listing names: what `answer.ts` and `rest.ts` both write.

import { optional } from '../../tools/vectors.ts';
import type { Account, Enterprise, Moment, Person, RepositoryInfo, Which } from '../src/index.ts';

/** A moment as a vector writes it, or `null`. */
export function time(at: Moment | undefined): string | null {
    return at === undefined ? null : at.toString();
}

/** An account as a vector writes it, or `null`. */
export function account(held: Account | undefined): unknown {
    return held === undefined ? null : { login: held.login(), bot: held.bot() };
}

/** An enterprise as a vector writes it, or `null`. */
export function enterprise(held: Enterprise | undefined): unknown {
    return held === undefined
        ? null
        : { id: held.id ?? null, slug: held.slug, name: held.name ?? null };
}

/** Someone git recorded as a vector writes them, or `null`. */
export function person(held: Person | undefined): unknown {
    return held === undefined
        ? null
        : { name: held.name(), email: held.email(), at: time(held.at()) };
}

/** A repository a forge describes beside something else, as a vector writes it. */
export function info(held: RepositoryInfo): unknown {
    const said = {
        id: held.id,
        name: held.name,
        title: held.title,
        path: held.path,
        url: held.url,
        visibility: held.visibility,
        topics: held.topics,
        properties: held.properties === undefined ? undefined : Object.fromEntries(held.properties),
        archived: held.archived,
        fork: held.fork,
        template: held.template,
        language: held.language,
    };
    return Object.fromEntries(Object.entries(said).map(([name, value]) => [name, value ?? null]));
}

/** Which items a listing names: every one where it names none. */
export function whichOf(value: unknown): Which {
    const which = optional(value) ?? 'all';
    if (which !== 'open' && which !== 'all') {
        throw new TypeError('no such which');
    }
    return which;
}
