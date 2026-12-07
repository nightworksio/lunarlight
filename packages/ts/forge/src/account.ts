// Who the forges name: an account that opened, merged or commented, and someone git recorded; and
// the page every listing of them is read from.

import type { Node } from '@nightworksio/lunarlight-json';

import type { Forge } from './forge.ts';
import type { Moment } from './moment.ts';
import { items, maybeText, members, root, text } from './read.ts';

/** What one page of a listing holds: the items asked for, and how many it lists in all. */
export type Page<T> = readonly [readonly T[], number];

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
    readonly #bot: boolean;

    private constructor(login: string, bot: boolean) {
        this.#login = login;
        this.#bot = bot;
    }

    /**
     * The account `node` describes, as `forge` names one: GitHub's and Forgejo's `login` and
     * `type`, GitLab's `username`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Account {
        if (forge === 'gitlab') {
            const username = text(members(node, ['username']), 'username');
            const bot =
                username.includes(TOKEN_BOT) ||
                GITLAB_BOT_ENDS.some((end) => username.endsWith(end));
            return new Account(username, bot);
        }
        const found = members(node, ['login', 'type']);
        const login = text(found, 'login');
        return new Account(login, maybeText(found, 'type') === BOT || login.endsWith(BOT_SUFFIX));
    }

    /**
     * The account `node` describes, where it describes one and is not `null`.
     *
     * @internal
     */
    static maybe(forge: Forge, node: Node | undefined): Account | undefined {
        return node === undefined ? undefined : Account.read(forge, node);
    }

    /** Its login, as the forge writes it: GitHub's and Forgejo's `login`, GitLab's `username`. */
    login(): string {
        return this.#login;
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

/** Someone git recorded as a commit's author or committer. */
export class Person {
    readonly #name: string;
    readonly #email: string;
    readonly #at: Moment | undefined;

    /** @internal */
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

/** Each of the items of a page, read by `read`, and how many the page lists. */
export function paged<T>(
    forge: Forge,
    body: string,
    read: (forge: Forge, node: Node) => T,
): Page<T> {
    const found = items(root(body)).map((item) => read(forge, item));
    return [found, found.length];
}
