// A GitHub check suite, read from the JSON GitHub writes it in.

import type { Node } from '@nightworksio/lunarlight-json';

import { type CheckState, runState } from './check.ts';
import type { Moment } from './moment.ts';
import { atAny, maybe, maybeText, members, number, text } from './read.ts';

/** What a check suite holds. */
interface SuiteFields {
    readonly id: number;
    readonly app: string | undefined;
    readonly appName: string | undefined;
    readonly reference: string | undefined;
    readonly sha: string;
    readonly state: CheckState;
    readonly said: string;
    readonly created: Moment | undefined;
    readonly updated: Moment | undefined;
}

/** A GitHub check suite: the check runs one app made of one commit. */
export class CheckSuite {
    readonly #of: SuiteFields;

    private constructor(fields: SuiteFields) {
        this.#of = fields;
    }

    /**
     * The check suite `node` describes, as GitHub writes one.
     *
     * @internal
     */
    static read(node: Node): CheckSuite {
        const found = members(node);
        const status = maybeText(found, 'status') ?? 'queued';
        const conclusion = maybeText(found, 'conclusion');
        const app = maybe(found, 'app');
        const made = app === undefined ? undefined : members(app);
        return new CheckSuite({
            id: number(found, 'id'),
            app: made === undefined ? undefined : maybeText(made, 'slug'),
            appName: made === undefined ? undefined : maybeText(made, 'name'),
            reference: maybeText(found, 'head_branch'),
            sha: text(found, 'head_sha'),
            state: runState(status, conclusion),
            said: conclusion ?? status,
            created: atAny(maybeText(found, 'created_at')),
            updated: atAny(maybeText(found, 'updated_at')),
        });
    }

    /** Its id on GitHub. */
    id(): number {
        return this.#of.id;
    }

    /** The slug of the app it is of, where GitHub names it. */
    app(): string | undefined {
        return this.#of.app;
    }

    /** The name of the app it is of, where GitHub names it. */
    appName(): string | undefined {
        return this.#of.appName;
    }

    /** The branch it ran on, where GitHub names it. */
    reference(): string | undefined {
        return this.#of.reference;
    }

    /** The commit it ran on. */
    sha(): string {
        return this.#of.sha;
    }

    /** Where it stands: pending until it is done, then passed or failed. */
    state(): CheckState {
        return this.#of.state;
    }

    /**
     * GitHub's own word for where it stands, which {@link CheckSuite.state} reads: its conclusion,
     * or its status before it has one, `queued` where it says neither.
     */
    said(): string {
        return this.#of.said;
    }

    /** When it was made, where GitHub says. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it last changed, where GitHub says. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }
}
