// A forge's answer read as the Rust crate reads it into its types, by name: a member it names is
// read as the type it names, a member it does not name is passed over, and a member it names
// written twice is refused. A member is refused as it is read, so what is read is what is named,
// and every member the crate's type names is read, the ones it keeps nothing of too. Whatever is
// not as it is read is `malformed`.

import { isWhole, textOf } from '@nightworksio/lunarlight-shared';
import { Limits, type Node, parse } from '@nightworksio/lunarlight-json';

import { ForgeError } from './error.ts';
import { Moment } from './moment.ts';

/** The arrays and objects open at once that the Rust crate's reader takes: it refuses the 128th. */
const MOST_DEPTH = 127;

/**
 * The name each node read was asked for by, which a refusal says it is of: a member's own, and that
 * of the member that holds it for an item of a list or a value of a map, whose own name is part of
 * the answer. A name is kept only where this package asked for it, so none is ever what an answer
 * holds, which may be a secret.
 */
const NAMED = new WeakMap<Node, string>();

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
            throw malformed(name);
        }
        const member = this.#once.get(name);
        if (member !== undefined) {
            NAMED.set(member, name);
        }
        return member;
    }
}

/**
 * That the answer is not the JSON it should be, at `at` where one part of it is at fault: the name
 * of the member asked for, or the node that is not what it is read as, which is told by the name it
 * was asked for by.
 */
export function malformed(at?: Node | string): ForgeError {
    const detail = typeof at === 'object' ? NAMED.get(at) : at;
    return new ForgeError('malformed', { detail });
}

/**
 * What the list or the map `node` is holds, each told by the name `node` was asked for by, where one
 * of them is not what it is read as.
 */
export function within(node: Node): readonly Node[] {
    const name = NAMED.get(node);
    if (name !== undefined) {
        for (const held of node.children) {
            NAMED.set(held, name);
        }
    }
    return node.children;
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
        return parse(body, new Limits().bytes(Number.MAX_SAFE_INTEGER).depth(MOST_DEPTH)).root();
    } catch {
        throw malformed();
    }
}

/** The members of the object `node` is, by their keys. */
export function members(node: Node): Members {
    if (node.kind !== 'object') {
        throw malformed(node);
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
        throw malformed(node);
    }
    return within(node);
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
        throw malformed(name);
    }
    return member;
}

/** What the string `node` is says. */
export function textIn(node: Node): string {
    if (node.kind !== 'string' || typeof node.said !== 'string') {
        throw malformed(node);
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
    return wholeIn(needed(found, name));
}

/** The whole number `node` is, as {@link number} reads one. */
export function wholeIn(node: Node): number {
    const written = node.kind === 'number' ? node.said : undefined;
    if (
        typeof written !== 'string' ||
        !isWhole(written) ||
        Number(written) > Number.MAX_SAFE_INTEGER
    ) {
        throw malformed(node);
    }
    return Number(written);
}

/**
 * What `text` holds before the last `mark` in it, where it holds one: the path a reference such as
 * GitLab's `group/project#12` names before its last `#`.
 */
export function beforeLast(text: string, mark: string): string | undefined {
    const at = text.lastIndexOf(mark);
    return at < 0 ? undefined : text.slice(0, at);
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
        throw malformed(node);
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

/** The member `name`, a list of texts, and none where it is not written or is `null`. */
export function maybeTexts(found: Members, name: string): string[] {
    const member = maybe(found, name);
    return member === undefined ? [] : items(member).map(textIn);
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
