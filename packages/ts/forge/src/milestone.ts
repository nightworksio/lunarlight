// A repository's milestones: listed, and read by their number.
//
// A GitLab group's own milestones, and one read by its id, are the `forge-contents` family's.

import { daysIn } from '@nightworksio/lunarlight-calendar';
import type { Node } from '@nightworksio/lunarlight-json';

import type { Page } from './account.ts';
import { type Forge, type State, type Which, sizedBy, stateOf } from './forge.ts';
import { Get } from './flow.ts';
import { Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { numbered } from './names.ts';
import {
    at,
    atAny,
    items,
    malformed,
    maybeNumber,
    maybeText,
    members,
    number,
    root,
    text,
} from './read.ts';
import type { Repository } from './repository.ts';

/** What a milestone holds. */
interface MilestoneFields {
    readonly number: number;
    readonly id: number;
    readonly group: number | undefined;
    readonly title: string;
    readonly description: string | undefined;
    readonly state: State;
    readonly due: string | undefined;
    readonly openIssues: number | undefined;
    readonly closedIssues: number | undefined;
    readonly url: string | undefined;
    readonly created: Moment | undefined;
    readonly updated: Moment | undefined;
    readonly closed: Moment | undefined;
}

/** What reads a time a forge writes, where it writes one. */
type When = (written: string | undefined) => Moment | undefined;

/** A milestone, as any of the forges describes it. */
export class Milestone {
    readonly #of: MilestoneFields;

    private constructor(fields: MilestoneFields) {
        this.#of = fields;
    }

    /**
     * The milestone `node` describes, as `forge` writes one, GitLab's times read by `when`, as its
     * webhooks write a time another way than its API does.
     */
    static read(forge: Forge, node: Node, when: When = atAny): Milestone {
        return new Milestone(
            forge === 'gitlab' ? labMilestone(node, when) : hubMilestone(forge, node),
        );
    }

    /**
     * The milestones one page of `forge`'s lists, and how many: a listing's reader of its pages,
     * which it is handed alone.
     */
    static readonly page: (forge: Forge, body: string) => Page<Milestone> = (forge, body) => {
        const listed = items(root(body));
        return [listed.map((node) => Milestone.read(forge, node)), listed.length];
    };

    /**
     * The number it is read by: GitHub's `number`, GitLab's `iid` and Forgejo's `id`, which is the
     * one each shows on its page.
     */
    number(): number {
        return this.#of.number;
    }

    /**
     * Its id: GitLab's, which it gives each milestone apart from its number and which a milestone
     * is read by; elsewhere its number, which is its id.
     */
    id(): number {
        return this.#of.id;
    }

    /** The id of the GitLab group it is of, where it is a group's and not a project's. */
    group(): number | undefined {
        return this.#of.group;
    }

    /** Its title. */
    title(): string {
        return this.#of.title;
    }

    /** What it says of itself, where it says anything. */
    description(): string | undefined {
        return this.#of.description;
    }

    /** Whether it is open or closed: GitLab's `active` is open. */
    state(): State {
        return this.#of.state;
    }

    /**
     * The day it is due, where it has one, written `YYYY-MM-DD`: GitLab's `due_date`, and the day
     * in UTC of GitHub's and Forgejo's `due_on`, which GitHub writes as a moment on that day.
     */
    due(): string | undefined {
        return this.#of.due;
    }

    /**
     * How many of its issues are open, on GitHub and Forgejo, which count them; GitLab says
     * nothing.
     */
    openIssues(): number | undefined {
        return this.#of.openIssues;
    }

    /** How many of its issues are closed, on GitHub and Forgejo. */
    closedIssues(): number | undefined {
        return this.#of.closedIssues;
    }

    /** Its web page, on GitHub and GitLab; Forgejo names none. */
    url(): string | undefined {
        return this.#of.url;
    }

    /** When it was made, where the forge says. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it last changed, where the forge says. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }

    /** When it was closed, on GitHub and Forgejo, where it was. */
    closed(): Moment | undefined {
        return this.#of.closed;
    }
}

/** A milestone, as GitHub describes it, and Forgejo, which numbers it by its `id`. */
function hubMilestone(forge: Forge, node: Node): MilestoneFields {
    const found = members(node);
    const read = {
        number: maybeNumber(found, 'number'),
        id: maybeNumber(found, 'id'),
        title: text(found, 'title'),
        description: maybeText(found, 'description'),
        state: text(found, 'state'),
        openIssues: maybeNumber(found, 'open_issues'),
        closedIssues: maybeNumber(found, 'closed_issues'),
        url: maybeText(found, 'html_url'),
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
        closed: maybeText(found, 'closed_at'),
        due: maybeText(found, 'due_on'),
    };
    // The day in UTC of the moment GitHub writes, as a moment is written back in UTC.
    const due = read.due === undefined ? undefined : at(read.due).toString().split('T')[0];
    const counted = forge === 'github' ? read.number : read.id;
    if (counted === undefined) {
        throw malformed();
    }
    return {
        number: counted,
        id: counted,
        group: undefined,
        title: read.title,
        description: read.description,
        state: opened(read.state, 'open'),
        due,
        openIssues: read.openIssues,
        closedIssues: read.closedIssues,
        url: read.url,
        created: atAny(read.created),
        updated: atAny(read.updated),
        closed: atAny(read.closed),
    };
}

/** A milestone, as GitLab describes it, its times read by `when`. */
function labMilestone(node: Node, when: When): MilestoneFields {
    const found = members(node);
    const read = {
        id: number(found, 'id'),
        number: number(found, 'iid'),
        project: maybeNumber(found, 'project_id'),
        group: maybeNumber(found, 'group_id'),
        title: text(found, 'title'),
        description: maybeText(found, 'description'),
        state: text(found, 'state'),
        due: maybeText(found, 'due_date'),
        url: maybeText(found, 'web_url'),
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
    };
    return {
        number: read.number,
        id: read.id,
        // GitLab names the group of a group's milestone, and the project of a project's.
        group: read.project === undefined ? read.group : undefined,
        title: read.title,
        description: read.description,
        state: opened(read.state, 'active'),
        due: read.due === undefined ? undefined : day(read.due),
        openIssues: undefined,
        closedIssues: undefined,
        url: read.url,
        created: when(read.created),
        updated: when(read.updated),
        closed: undefined,
    };
}

/**
 * The state `said` is, `open` being what the forge says of an open milestone.
 *
 * @throws {ForgeError} `malformed` where it is neither that nor `closed`
 */
function opened(said: string, open: string): State {
    if (said === 'closed') {
        return 'closed';
    }
    if (said === open) {
        return 'open';
    }
    throw malformed();
}

/**
 * The day `written` writes, as `YYYY-MM-DD` alone, of a month that has it.
 *
 * @throws {ForgeError} `malformed` where it writes no day that way
 */
export function day(written: string): string {
    const parts = /^(\d{4})-(\d{2})-(\d{2})$/u.exec(written);
    if (parts === null) {
        throw malformed();
    }
    const [year, month, date] = parts.slice(1).map(Number) as [number, number, number];
    // A month that is none has no days, so no date is of it.
    if (date < 1 || date > daysIn(year, month)) {
        throw malformed();
    }
    return written;
}

/**
 * The milestone `forge` answered with: on GitLab, the first its listing holds, where it holds any.
 */
function one(forge: Forge, body: string): Milestone | undefined {
    return forge === 'gitlab'
        ? Milestone.page(forge, body)[0][0]
        : Milestone.read(forge, root(body));
}

/**
 * The flow that lists `repository`'s milestones `which` names.
 *
 * @internal
 */
export function milestones(repository: Repository, which: Which): Listing<Milestone> {
    const forge = repository.forge();
    const size = String(repository.api().readWithin().pageOn(forge));
    let tail = `/milestones?state=${stateOf(which, forge)}&${sizedBy(forge)}=${size}`;
    if (forge === 'gitlab') {
        tail =
            which === 'open'
                ? `/milestones?state=active&per_page=${size}`
                : `/milestones?per_page=${size}`;
    }
    return new Listing(repository.api(), repository.url() + tail, Milestone.page);
}

/**
 * The flow that reads `repository`'s milestone `number`.
 *
 * @internal
 */
export function milestone(repository: Repository, number: number): Get<Milestone> {
    const named = numbered(number);
    const forge = repository.forge();
    const tail = forge === 'gitlab' ? `/milestones?iids%5B%5D=${named}` : `/milestones/${named}`;
    return new Get(forge, repository.api().request('GET', repository.url() + tail), one);
}
