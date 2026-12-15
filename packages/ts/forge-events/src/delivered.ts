// What every webhook delivery's body is read with, past the core's readers: a time as GitLab writes
// most of the times in its webhooks, and the repository a delivery names, each forge's way.

import {
    type Members,
    at,
    members,
    needed,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Moment } from '@nightworksio/lunarlight-forge';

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

/** The full path of the repository GitHub, Forgejo and Gitea name as `repository`. */
export function hubRepository(found: Members): string {
    return text(members(needed(found, 'repository')), 'full_name');
}

/** The full path of the project GitLab names as `project`. */
export function labProject(found: Members): string {
    return text(members(needed(found, 'project')), 'path_with_namespace');
}
