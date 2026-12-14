// A forge's answer read as the Rust crate reads it into its types, by name: a member it names is
// read as the type it names, a member it does not name is passed over, and a member it names
// written twice is refused. Whatever is not as it is read is `malformed`.

import { textOf } from '@nightworksio/lunarlight-bytes';
import { Limits, type Node, parse } from '@nightworksio/lunarlight-json';

import { ForgeError } from './error.ts';
import { Moment } from './moment.ts';

/** The arrays and objects open at once that the Rust crate's reader takes: it refuses the 128th. */
const DEPTH = 127;

/** The members of an object, by their keys. */
export type Members = ReadonlyMap<string, Node>;

/** That the answer is not the JSON it should be. */
export function malformed(): ForgeError {
    return new ForgeError('malformed');
}

/** The text `body` is, where it is UTF-8. */
export function bodyText(body: Uint8Array | string): string {
    const text = typeof body === 'string' ? body : textOf(body);
    if (text === undefined) {
        throw malformed();
    }
    return text;
}

/** The value `body` is, read whole, where it is JSON. */
export function root(body: string): Node {
    try {
        return parse(body, new Limits().bytes(Number.MAX_SAFE_INTEGER).depth(DEPTH)).root();
    } catch {
        throw malformed();
    }
}

/** The members of the object `node` is, by their keys, where none of `known` is written twice. */
export function members(node: Node, known: readonly string[]): Members {
    if (node.kind !== 'object') {
        throw malformed();
    }
    const found = new Map<string, Node>();
    for (const member of node.children) {
        const name = member.name();
        if (member.shadowed && known.includes(name)) {
            throw malformed();
        }
        found.set(name, member);
    }
    return found;
}

/** The items of the list `node` is. */
export function items(node: Node): readonly Node[] {
    if (node.kind !== 'array') {
        throw malformed();
    }
    return node.children;
}

/** The member `name`, where it is written and is not `null`. */
export function maybe(found: Members, name: string): Node | undefined {
    const member = found.get(name);
    return member === undefined || member.kind === 'null' ? undefined : member;
}

/** The member `name`, which is written, and is not `null`. */
export function needed(found: Members, name: string): Node {
    const member = maybe(found, name);
    if (member === undefined) {
        throw malformed();
    }
    return member;
}

/** What the string `node` is says. */
export function textIn(node: Node): string {
    if (node.kind !== 'string' || typeof node.said !== 'string') {
        throw malformed();
    }
    return node.said;
}

/** The member `name`, a text. */
export function text(found: Members, name: string): string {
    return textIn(needed(found, name));
}

/** The member `name`, a text, where it is written and is not `null`. */
export function maybeText(found: Members, name: string): string | undefined {
    const member = maybe(found, name);
    return member === undefined ? undefined : textIn(member);
}

/**
 * The member `name`, a whole number of none or more, written as one, and no larger than 2^53 − 1,
 * which a number holds exactly, as every language reads one alike.
 */
export function number(found: Members, name: string): number {
    const member = needed(found, name);
    const written = member.kind === 'number' && typeof member.said === 'string' ? member.said : '';
    if (!/^(?:0|[1-9]\d*)$/.test(written) || Number(written) > Number.MAX_SAFE_INTEGER) {
        throw malformed();
    }
    return Number(written);
}

/** The member `name`, a number as {@link number} reads one, where it is written and is not `null`. */
export function maybeNumber(found: Members, name: string): number | undefined {
    return maybe(found, name) === undefined ? undefined : number(found, name);
}

/**
 * The number the digits `written` are, where they are digits alone, at least one, of a number no
 * larger than 2^53 − 1: an id a forge writes as a text, or at the end of one.
 */
export function digits(written: string): number {
    if (!/^\d+$/u.test(written) || Number(written) > Number.MAX_SAFE_INTEGER) {
        throw malformed();
    }
    return Number(written);
}

/**
 * `written`, where it holds something: a forge writes an empty text where it has nothing to say,
 * as GitHub does of a deployment's description.
 */
export function given(written: string | undefined): string | undefined {
    return written === '' ? undefined : written;
}

/** The bool `node` is. */
function flagIn(node: Node): boolean {
    if (node.kind !== 'bool' || typeof node.said !== 'boolean') {
        throw malformed();
    }
    return node.said;
}

/** The member `name`, a bool, and false where it is not written. One written as `null` is no bool. */
export function flag(found: Members, name: string): boolean {
    const member = found.get(name);
    return member === undefined ? false : flagIn(member);
}

/** The member `name`, a bool, which is written, and is not `null`. */
export function needFlag(found: Members, name: string): boolean {
    return flagIn(needed(found, name));
}

/** The member `name`, a bool, where it is written and is not `null`. */
export function maybeFlag(found: Members, name: string): boolean | undefined {
    const member = maybe(found, name);
    return member === undefined ? undefined : flagIn(member);
}

/** The member `name`, a list, and none where it is not written. One written as `null` is no list. */
export function listed(found: Members, name: string): readonly Node[] {
    const member = found.get(name);
    return member === undefined ? [] : items(member);
}

/** The member `name`, a list of texts, and none where it is not written. */
export function texts(found: Members, name: string): string[] {
    return listed(found, name).map(textIn);
}

/** The names of the labels GitHub and Forgejo list as `labels`, each an object that names one. */
export function labels(found: Members): string[] {
    return listed(found, 'labels').map((label) => text(members(label, ['name']), 'name'));
}

/** The moment `written` writes, as RFC 3339 does, with any offset. */
export function at(written: string): Moment {
    const moment = Moment.parse(written);
    if (moment === undefined) {
        throw malformed();
    }
    return moment;
}

/** The moment `written` writes, where it writes one. */
export function atAny(written: string | undefined): Moment | undefined {
    return written === undefined ? undefined : at(written);
}

/** What GitLab writes after the time of day in a webhook's times, which are in UTC. */
const GITLAB_UTC = ' UTC';

/**
 * The moment `written` writes, as RFC 3339 does, with any offset, or as GitLab writes most of the
 * times in its webhooks, a date and a time of day in UTC parted by a space and followed by ` UTC`:
 * `2026-10-28 21:42:40 UTC`.
 */
export function hookAt(written: string): Moment {
    if (written.endsWith(GITLAB_UTC)) {
        const civil = written.slice(0, -GITLAB_UTC.length);
        const space = civil.indexOf(' ');
        if (space >= 0) {
            return at(`${civil.slice(0, space)}T${civil.slice(space + 1)}Z`);
        }
    }
    return at(written);
}

/** The moment `written` writes as {@link hookAt} reads one, where it writes one. */
export function hookAtAny(written: string | undefined): Moment | undefined {
    return written === undefined ? undefined : hookAt(written);
}

/** The full path of the repository GitHub, Forgejo and Gitea name as `repository`. */
export function hubRepository(found: Members): string {
    return text(members(needed(found, 'repository'), ['full_name']), 'full_name');
}

/** The full path of the project GitLab names as `project`. */
export function labProject(found: Members): string {
    return text(members(needed(found, 'project'), ['path_with_namespace']), 'path_with_namespace');
}
