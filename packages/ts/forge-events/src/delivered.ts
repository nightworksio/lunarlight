// What every webhook delivery's body is read with, past the core's readers: a time as GitLab writes
// most of the times in its webhooks, and the repository a delivery names, each forge's way.

import type { Account, Forge, Moment, RepositoryInfo } from '@nightworksio/lunarlight-forge';
import {
    type Members,
    at,
    hubInfo,
    labInfo,
    needed,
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
 * The moment `written` writes, as RFC 3339 does, with any offset, or as GitLab writes most of the
 * times in its webhooks: `2026-10-28 21:42:40 UTC`.
 */
export function hookAt(written: string): Moment {
    return at(written.replace(GITLAB_TIME, 'T$1Z'));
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

/** The repository GitHub, Forgejo and Gitea describe as `repository`, as `forge` writes it. */
export function hubRepository(forge: Forge, found: Members): RepositoryInfo {
    return hubInfo(forge, needed(found, 'repository'));
}

/** The project GitLab describes as `project`. */
export function labProject(found: Members): RepositoryInfo {
    return labInfo(needed(found, 'project'));
}
