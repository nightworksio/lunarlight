// A forge's answer read as the Rust crate reads it into its types, by name: a member it names is
// read as the type it names, a member it does not name is passed over, and a member it names
// written twice is refused. A member is refused as it is read, so what is read is what is named,
// and every member the crate's type names is read, the ones it keeps nothing of too. Whatever is
// not as it is read is `malformed`.

import { textOf } from '@nightworksio/lunarlight-bytes';
import { Limits, type Node, parse } from '@nightworksio/lunarlight-json';

import { ForgeError } from './error.ts';
import { Moment } from './moment.ts';

/** The arrays and objects open at once that the Rust crate's reader takes: it refuses the 128th. */
const DEPTH = 127;

/**
 * The members of an object, by their keys, each of them refused as it is read where it is written
 * twice: the Rust crate refuses a member its type names written twice, and passes over twice any
 * other.
 */
export class Members {
    readonly #once = new Map<string, Node>();
    readonly #twice = new Set<string>();

    /** @internal */
    constructor(children: readonly Node[]) {
        for (const member of children) {
            const name = member.name();
            if (member.shadowed) {
                this.#twice.add(name);
            } else {
                this.#once.set(name, member);
            }
        }
    }

    /** The member `name`, where it is written, and refused where it is written twice. */
    get(name: string): Node | undefined {
        if (this.#twice.has(name)) {
            throw malformed();
        }
        return this.#once.get(name);
    }
}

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

/** The members of the object `node` is, by their keys. */
export function members(node: Node): Members {
    if (node.kind !== 'object') {
        throw malformed();
    }
    return new Members(node.children);
}

/**
 * The member `name` of `node`, the last of them where it is written twice, as a value the Rust
 * crate reads whole keeps it, and nothing where it holds none: anything but an object holds none,
 * as an item of a list is named by nothing.
 */
export function lastIn(node: Node, name: string): Node | undefined {
    return node.children.findLast((member) => member.name() === name);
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
    const written = member.kind === 'number' ? member.said : undefined;
    if (
        typeof written !== 'string' ||
        !/^(?:0|[1-9]\d*)$/.test(written) ||
        Number(written) > Number.MAX_SAFE_INTEGER
    ) {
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
    // A bool alone says a boolean.
    if (typeof node.said !== 'boolean') {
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
    return listed(found, 'labels').map((label) => text(members(label), 'name'));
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
