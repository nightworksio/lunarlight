// What every webhook delivery's body is read with, past the core's readers: a time as GitLab writes
// most of the times in its webhooks, and the repository a delivery names, each forge's way.

import {
    Account,
    type Forge,
    type Moment,
    type RepositoryInfo,
} from '@nightworksio/lunarlight-forge';
import {
    type Members,
    at,
    hubInfo,
    labInfo,
    maybe,
    needed,
    text,
} from '@nightworksio/lunarlight-forge/family/read';

/**
 * The time of day of a time as GitLab writes most of the times in its webhooks, in UTC: a date and
 * a time of day parted by a space and followed by ` UTC`, `2026-10-28 21:42:40 UTC`. Neither holds
 * a space where it is a moment, and one that does is read as written, which is no moment either.
 * What is written around it is kept: the date before it, and after it what follows the `Z`, so a
 * text with more than the time, or a date with a space, is no moment.
 */
const GITLAB_TIME = / (\S+) UTC/u;

/**
 * A time as an older GitLab writes when a deployment changed: a date, a time of day and an offset
 * with no colon, parted by spaces, `2021-04-28 21:50:00 +0200`. The date before it is
 * kept as it is written, and with anything after it, it is no such time.
 */
const GITLAB_OFFSET = / (\S+) ([+-]\d{2})(\d{2})$/u;

/**
 * The moment `written` writes, as RFC 3339 does, with any offset, or as GitLab writes most of the
 * times in its webhooks, `2026-10-28 21:42:40 UTC`, or as an older one writes when a deployment
 * changed, `2021-04-28 21:50:00 +0200`.
 */
export function hookAt(written: string): Moment {
    return at(written.replace(GITLAB_TIME, 'T$1Z').replace(GITLAB_OFFSET, 'T$1$2:$3'));
}

/** The moment `written` writes as {@link hookAt} reads one, where it writes one. */
export function hookAtAny(written: string | undefined): Moment | undefined {
    return written === undefined ? undefined : hookAt(written);
}

/**
 * The moment the first of `written` that names one writes: a forge written in Go writes a time it
 * has none of as the first there is, or as the first of 1970, and neither is when anything of a
 * forge happened.
 */
export function latest(...written: readonly (string | undefined)[]): Moment | undefined {
    for (const text of written) {
        const moment = hookAtAny(text);
        if (moment !== undefined && moment.epochNanoseconds > 0n) {
            return moment;
        }
    }
    return undefined;
}

/**
 * Whether `acted`, the account GitLab's hook says acted, is its `author`, whom the hook names by an
 * id alone.
 */
export function wrote(acted: Account | undefined, author: number | undefined): boolean {
    return author !== undefined && acted?.id() === author;
}

/** The forge's own word for what happened, and who did it, which every event of {@link Happened} says. */
export interface Told {
    readonly said: string;
    readonly actor: Account | undefined;
}

/** What GitHub, Forgejo and Gitea say happened, their `action`, and who did it, their `sender`. */
export function hubTold(forge: Forge, found: Members): Told {
    return { said: text(found, 'action'), actor: sender(forge, found) };
}

/** Who GitHub, Forgejo and Gitea name as the `sender`: who did what the delivery tells. */
export function sender(forge: Forge, found: Members): Account | undefined {
    return Account.maybe(forge, maybe(found, 'sender'));
}

/** What an event says beside what it is of: the forge's own word for what happened, and who did it. */
export class Happened {
    readonly #told: Told;

    protected constructor(told: Told) {
        this.#told = told;
    }

    /** The forge's own word for what happened, empty where it says none. */
    said(): string {
        return this.#told.said;
    }

    /** Who did it, where the forge names them. */
    actor(): Account | undefined {
        return this.#told.actor;
    }
}

/** What an event of one repository says beside what it is of. */
export class HappenedIn extends Happened {
    readonly #source: RepositoryInfo;

    protected constructor(source: RepositoryInfo, told: Told) {
        super(told);
        this.#source = source;
    }

    /** The full path of the repository it happened in. */
    repository(): string {
        return this.#source.path;
    }

    /**
     * The repository it happened in, as the delivery describes it: its id, its page, who may see it
     * and the rest a caller routes or filters by, each where the forge says.
     */
    source(): RepositoryInfo {
        return this.#source;
    }
}

/** The repository GitHub, Forgejo and Gitea describe as `repository`, as `forge` writes it. */
export function hubRepository(forge: Forge, found: Members): RepositoryInfo {
    return hubInfo(forge, needed(found, 'repository'));
}

/** The project GitLab describes as `project`. */
export function labProject(found: Members): RepositoryInfo {
    return labInfo(needed(found, 'project'));
}
