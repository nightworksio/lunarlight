// How the vectors of `vectors/forge/` write a time, an account, someone git recorded, and which
// items a listing names: what `answer.ts` and `rest.ts` both write.

import { optional } from '../../tools/vectors.ts';
import type {
    Account,
    Comment,
    Enterprise,
    Moment,
    Person,
    Properties,
    RepositoryInfo,
    Review,
    Which,
} from '../src/index.ts';

/** A moment as a vector writes it, or `null`. */
export function time(at: Moment | undefined): string | null {
    return at === undefined ? null : at.toString();
}

/** An account as a vector writes it, or `null`. */
export function account(held: Account | undefined): unknown {
    return held === undefined ? null : { login: held.login(), bot: held.bot() };
}

/** An account as a vector writes one with its number, or `null`. */
export function identified(held: Account | undefined): unknown {
    return held === undefined
        ? null
        : { login: held.login(), bot: held.bot(), id: held.id() ?? null };
}

/** A review as a vector writes one. */
export function review(held: Review): unknown {
    return {
        id: held.id() ?? null,
        author: identified(held.author()),
        state: held.state(),
        said: held.said(),
        commit: held.commit() ?? null,
        association: held.association() ?? null,
        official: held.official() ?? null,
        dismissed: held.dismissed(),
        submitted: time(held.submitted()),
    };
}

/** A comment as a vector writes one whole, with when it changed and whether a system wrote it. */
export function comment(held: Comment): unknown {
    return {
        id: held.id(),
        body: held.body(),
        author: identified(held.author()),
        url: held.url() ?? null,
        created: time(held.created()),
        updated: time(held.updated()),
        system: held.system(),
    };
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

/** A repository's custom properties by name, or `null` where the forge did not say them. */
export function propertiesWritten(set: Properties | undefined): unknown {
    return set === undefined ? null : Object.fromEntries(set);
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
        properties: propertiesWritten(held.properties),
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
