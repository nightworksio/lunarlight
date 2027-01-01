// Who the forges name: an account that opened, merged or commented, and someone git recorded; and
// the page every listing of them is read from.

import { Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import type { Forge } from './forge.ts';
import type { Moment } from './moment.ts';
import { items, malformed, maybe, maybeNumber, maybeText, members, root, text } from './read.ts';

/** What one page of a listing holds: the items asked for, and how many it lists in all. */
export type Page<T> = readonly [readonly T[], number];

/**
 * One item a page lists, as a poll weighs it, and the item, where it is one the listing asks for:
 * GitHub lists its pull requests among its issues, and a page of them alone still says whether a
 * poll reads on.
 */
export type Weighed<T> = readonly [Stamped, T | undefined];

/** The kind of account GitHub names a bot's or an app's. */
const BOT = 'Bot';

/** What a bot's login ends with, on Forgejo too, which names no account kind. */
const BOT_SUFFIX = '[bot]';

/** What a GitLab project's or group's access token bot's username holds. */
const TOKEN_BOT = '_bot_';

/** What a GitLab service's bot's username ends with. */
const GITLAB_BOT_ENDS = ['-bot', '[bot]'];

/** An account on a forge: who opened, merged or commented. */
export class Account {
    readonly #login: string;
    readonly #id: number | undefined;
    readonly #bot: boolean;

    private constructor(login: string, id: number | undefined, bot: boolean) {
        this.#login = login;
        this.#id = id;
        this.#bot = bot;
    }

    /**
     * The account `node` describes, as `forge` names one: GitHub's and Forgejo's `login` and
     * `type`, GitLab's `username`.
     */
    static read(forge: Forge, node: Node): Account {
        if (forge === 'gitlab') {
            const found = members(node);
            const username = text(found, 'username');
            const bot =
                username.includes(TOKEN_BOT) ||
                GITLAB_BOT_ENDS.some((end) => username.endsWith(end));
            return new Account(username, maybeNumber(found, 'id'), bot);
        }
        const found = members(node);
        const login = text(found, 'login');
        const bot = maybeText(found, 'type') === BOT || login.endsWith(BOT_SUFFIX);
        return new Account(login, maybeNumber(found, 'id'), bot);
    }

    /** The account `node` describes, where it describes one and is not `null`. */
    static maybe(forge: Forge, node: Node | undefined): Account | undefined {
        return node === undefined ? undefined : Account.read(forge, node);
    }

    /**
     * The account GitHub or Forgejo tied a commit to as `node`, or nothing where it is no
     * account's: GitHub writes `null` or an empty object there.
     *
     * @throws {ForgeError} `malformed` where it is part of an account and names no login: a commit
     *   somebody's account is tied to is not to be read as nobody's
     * @internal
     */
    static tied(forge: Forge, node: Node | undefined): Account | undefined {
        if (node === undefined) {
            return undefined;
        }
        const found = members(node);
        const parts = [
            maybeText(found, 'login'),
            maybeNumber(found, 'id'),
            maybeText(found, 'type'),
        ];
        return parts.every((part) => part === undefined) ? undefined : Account.read(forge, node);
    }

    /** The account GitHub or Forgejo names by its login alone, as a push's commits do. */
    static named(login: string): Account {
        return new Account(login, undefined, login.endsWith(BOT_SUFFIX));
    }

    /** Its login, as the forge writes it: GitHub's and Forgejo's `login`, GitLab's `username`. */
    login(): string {
        return this.#login;
    }

    /**
     * The forge's number of it, where the answer names one: it stays the same where the login is
     * renamed, and GitLab asks a member's role by it, not by the login.
     */
    id(): number | undefined {
        return this.#id;
    }

    /**
     * Whether it is a bot's or an app's, as each forge marks one: GitHub's account of the kind
     * `Bot`; a login ending in `[bot]`, as GitHub's apps and Forgejo's bots are named; and on
     * GitLab a project's or a group's access token's bot, whose username holds `_bot_`, or one
     * ending in `-bot`.
     */
    bot(): boolean {
        return this.#bot;
    }
}

/**
 * An enterprise on GitHub, which an app may be installed on as it is on an account. It has no login:
 * its slug names it.
 */
export interface Enterprise {
    /** Its id, where GitHub's answer names it. */
    readonly id: number | undefined;
    /** Its slug, which names it in GitHub's URLs, as in `github.com/enterprises/<slug>`. */
    readonly slug: string;
    /** The name it shows, where GitHub's answer names it. */
    readonly name: string | undefined;
}

/** Whom an app is installed on: an account, or an enterprise. */
export interface Holder {
    readonly account?: Account;
    readonly enterprise?: Enterprise;
}

/**
 * Whom GitHub writes as `node` an app is installed on: an account by its `login`, or an enterprise,
 * which has none, by its `slug`.
 *
 * @internal
 */
export function holderIn(node: Node): Holder {
    const found = members(node);
    const read = {
        id: maybeNumber(found, 'id'),
        slug: maybeText(found, 'slug'),
        name: maybeText(found, 'name'),
    };
    if (maybe(found, 'login') !== undefined) {
        return { account: Account.read('github', node) };
    }
    const { slug } = read;
    if (slug === undefined) {
        throw malformed();
    }
    return { enterprise: { ...read, slug } };
}

/** Someone git recorded as a commit's author or committer. */
export class Person {
    readonly #name: string;
    readonly #email: string;
    readonly #at: Moment | undefined;

    /** Made by forge and the packages of its families, of what a forge answered. */
    constructor(name: string, email: string, when: Moment | undefined) {
        this.#name = name;
        this.#email = email;
        this.#at = when;
    }

    /** Their name. */
    name(): string {
        return this.#name;
    }

    /** Their email address, as git records it. */
    email(): string {
        return this.#email;
    }

    /** When they wrote or committed it, where the forge says. */
    at(): Moment | undefined {
        return this.#at;
    }
}

/** Each of the items of a page, weighed by `weigh`. */
export function weighed<T>(
    forge: Forge,
    body: string,
    weigh: (forge: Forge, node: Node) => Weighed<T>,
): readonly Weighed<T>[] {
    return items(root(body)).map((item) => weigh(forge, item));
}

/**
 * An issue or a pull request as a poll weighs it: by its number, and when it last changed, else
 * when it was opened, each as the forge writes it, so one whose time cannot be read is weighed by
 * its number alone.
 */
export function changed(number: number, created: string, updated: string | undefined): Stamped {
    return Stamped.written(String(number), updated ?? created);
}

/**
 * An item a poll weighs by its id and `at`, when it last changed, else when it was made, where the
 * forge says, so one with no such time is weighed by its id alone.
 */
export function changedAt(id: number, at: Moment | undefined): Stamped {
    return new Stamped(String(id), at?.epochNanoseconds);
}
