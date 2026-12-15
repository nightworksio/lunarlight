// An account a pull request names, with the forge's number of it beside its login.

import { Account, type Forge } from '@nightworksio/lunarlight-forge';
import { maybeNumber, members } from '@nightworksio/lunarlight-forge/family/read';

import type { Node } from './node.ts';

/**
 * An account on a forge, as the core's `Account` names one, with the forge's number of it: the
 * number stays the same where the login is renamed, and GitLab asks a member's role by it, not by
 * the login.
 */
export class Identified {
    readonly #account: Account;
    readonly #id: number | undefined;

    private constructor(account: Account, id: number | undefined) {
        this.#account = account;
        this.#id = id;
    }

    /**
     * The account `node` describes, as `forge` names one, with its `id` where it names one.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Identified {
        return new Identified(Account.read(forge, node), maybeNumber(members(node), 'id'));
    }

    /**
     * The account `node` describes, where it describes one and is not `null`.
     *
     * @internal
     */
    static maybe(forge: Forge, node: Node | undefined): Identified | undefined {
        return node === undefined ? undefined : Identified.read(forge, node);
    }

    /** The account, as the core names one. */
    account(): Account {
        return this.#account;
    }

    /** Its login, as the forge writes it. */
    login(): string {
        return this.#account.login();
    }

    /** Whether it is a bot's or an app's, as the core's `Account` tells one. */
    bot(): boolean {
        return this.#account.bot();
    }

    /** The forge's number of it, where the answer names one. */
    id(): number | undefined {
        return this.#id;
    }
}
