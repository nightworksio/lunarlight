// The names a request is asked with: a tag, a branch or a commit as a segment of a path or a value
// of a query, a number, and a kept comment's marker, each refused where no forge would read it.

import { longerThan, utf8 } from '@nightworksio/lunarlight-shared';
import { percentEncode, percentForm } from '@nightworksio/lunarlight-encoding';
import { isSegmentValue } from '@nightworksio/lunarlight-http';

import { ForgeError } from './error.ts';

/**
 * The most bytes of a repository's path read. GitLab's longest, a top group and twenty subgroups
 * each of 255 bytes, would be longer, and is not one anybody names.
 */
export const MOST_PATH = 1024;

/** The most names a GitLab project's path holds: its top group, 20 subgroups and its own name. */
export const MOST_GITLAB_NAMES = 22;

/** The most bytes of a tag, a branch or a commit read where it is named in a request. */
export const MOST_NAME = 1024;

/**
 * The largest number of an issue, a pull request, a comment, a label or a GitLab project that is
 * read or asked for: 2^53 − 1, the largest whole number every language holds exactly, as
 * JavaScript's numbers hold none larger. No forge numbers anything past it.
 */
export const MOST_NUMBER: number = Number.MAX_SAFE_INTEGER;

/**
 * `number`, an issue's, a pull request's or a label's, as a path writes it: a whole number of none
 * or more, and no larger than {@link MOST_NUMBER}.
 *
 * @throws {ForgeError} `bad_name` where it is no such number
 */
export function numbered(number: number): string {
    if (!Number.isInteger(number) || number < 0 || number > MOST_NUMBER) {
        throw new ForgeError('bad_name');
    }
    return String(number);
}

/**
 * Whether `marker` may be written inside an HTML comment, and found there alone: a line of no more
 * than {@link MOST_NAME} bytes, not blank, that neither holds `--`, `<` or `>` nor starts or ends
 * with `-`, any of which would end the comment early or leave it open.
 */
export function marked(marker: string): boolean {
    return (
        !blank(marker) &&
        utf8(marker).length <= MOST_NAME &&
        !marker.includes('--') &&
        !marker.startsWith('-') &&
        !marker.endsWith('-') &&
        !/[<>\n\r]/u.test(marker)
    );
}

/** Whether `text` holds nothing but white space. */
export function blank(text: string): boolean {
    return /^\p{White_Space}*$/u.test(text);
}

/** `name` as one segment of a path: every byte but a letter, a digit and `-._~` escaped. */
export function escaped(name: string): string {
    return percentEncode(name);
}

/**
 * `name`, a tag, a branch or a commit, as one segment of a path.
 *
 * @throws {ForgeError} `bad_name` where it is empty, `.` or `..`, or longer than {@link MOST_NAME}
 */
export function segment(name: string): string {
    if (!isSegmentValue(name) || longerThan(name, MOST_NAME)) {
        throw new ForgeError('bad_name');
    }
    return escaped(name);
}

/**
 * `name`, a branch to be made, where git names a branch so, as `git check-ref-format --branch`
 * holds one: a forge refuses another, and GitHub refuses it as it refuses a branch that is there,
 * so a caller that makes the branch where it is not there would take the refusal for another's
 * having made it.
 *
 * @throws {ForgeError} `bad_name` where it is empty, `.` or `..`, or longer than
 *   {@link MOST_NAME}; where it starts with `-`, is `@` or `HEAD`, or ends with `.`; where it holds
 *   `..`, `@{`, a control character, a space or any of `~^:?*[\`; or where a name between its
 *   `/`s is empty, starts with `.` or ends with `.lock`
 */
export function branchNamed(name: string): void {
    segment(name);
    const refused =
        name.startsWith('-') ||
        name === '@' ||
        name === 'HEAD' ||
        name.endsWith('.') ||
        name.includes('..') ||
        name.includes('@{') ||
        /[~^:?*[\\]/u.test(name) ||
        // A control character, or a space, which sorts just after them.
        Array.from(name).some((char) => char <= ' ' || char === '\u007f') ||
        name
            .split('/')
            .some((part) => part === '' || part.startsWith('.') || part.endsWith('.lock'));
    if (refused) {
        throw new ForgeError('bad_name');
    }
}

/**
 * `name`, a branch or a commit, as a value of a form's query: a space as `+`, and every byte but a
 * letter, a digit and `*-._` escaped.
 *
 * @throws {ForgeError} `bad_name` where it is empty or longer than {@link MOST_NAME}
 */
export function queried(name: string): string {
    if (name === '' || longerThan(name, MOST_NAME)) {
        throw new ForgeError('bad_name');
    }
    return percentForm(name);
}
