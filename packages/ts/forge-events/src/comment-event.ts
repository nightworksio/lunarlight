// A comment written, edited or deleted, on whatever it is on, as a webhook delivers it.

import { Account, Comment, type Forge, type RepositoryInfo } from '@nightworksio/lunarlight-forge';
import {
    type Members,
    flag,
    given,
    maybe,
    maybeNumber,
    maybeText,
    members,
    needed,
    number,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import {
    type Told,
    HappenedIn,
    hookAt,
    hookAtAny,
    hubRepository,
    hubTold,
    labProject,
    wrote,
} from './delivered.ts';

/** The event GitLab names a note that not everyone may read by. */
export const CONFIDENTIAL_NOTE = 'Confidential Note Hook';

/** What the body of such a note's event names it. */
const CONFIDENTIAL_TYPE = 'confidential_note';

/**
 * What a comment event did, as each forge's actions are read into one: wrote it (`created`:
 * `created`, and GitLab's `create`, which an older GitLab sends with no action); edited it
 * (`edited`: `edited`, GitLab's `update`); deleted it (`deleted`, on GitHub and Forgejo); or
 * anything else (`other`), which the event's {@link CommentEvent.said} names.
 */
export type CommentAction = 'created' | 'edited' | 'deleted' | 'other';

/** Every comment action, in the order Rust lists them. */
export const COMMENT_ACTIONS: readonly CommentAction[] = ['created', 'edited', 'deleted', 'other'];

/** GitLab's words for the actions, each with the action it names. */
const GITLAB_ACTIONS: ReadonlyMap<string, CommentAction> = new Map<string, CommentAction>([
    ['', 'created'],
    ['create', 'created'],
    ['update', 'edited'],
]);

/** The action `forge` names `said`. */
function actionOf(forge: Forge, said: string): CommentAction {
    const named =
        forge === 'gitlab'
            ? GITLAB_ACTIONS.get(said)
            : COMMENT_ACTIONS.find((action) => action === said);
    return named ?? 'other';
}

/**
 * What a comment is on: an issue (`issue`); a pull request, or GitLab's merge request, or a line of
 * one (`pull`); a commit (`commit`); one of GitLab's snippets (`snippet`); or anything else
 * (`other`), such as a design of a GitLab issue.
 */
export type CommentOn = 'issue' | 'pull' | 'commit' | 'snippet' | 'other';

/** Everything a comment may be on, in the order Rust lists them. */
export const COMMENT_ONS: readonly CommentOn[] = ['issue', 'pull', 'commit', 'snippet', 'other'];

/** What a comment is on, as the delivery names it. */
interface Target {
    readonly on: CommentOn;
    readonly number?: number | undefined;
    readonly title?: string | undefined;
    readonly url?: string | undefined;
    readonly sha?: string | undefined;
}

/** What GitHub's, Forgejo's or Gitea's comment is on. */
function hubTarget(found: Members): Target {
    const sha = given(maybeText(members(needed(found, 'comment')), 'commit_id'));
    // Whether the issue is a pull request, as Forgejo says it.
    const pulled = flag(found, 'is_pull');
    const [issue, pull] = ['issue', 'pull_request'].map((name) => {
        const written = maybe(found, name);
        if (written === undefined) {
            return undefined;
        }
        const named = members(written);
        const target = {
            number: number(named, 'number'),
            title: text(named, 'title'),
            url: maybeText(named, 'html_url'),
            sha,
        };
        const on: CommentOn =
            name === 'pull_request' || pulled || maybe(named, 'pull_request') !== undefined
                ? 'pull'
                : 'issue';
        return { ...target, on };
    });
    return issue ?? pull ?? { on: sha === undefined ? 'other' : 'commit', sha };
}

/** What GitLab's note is on. */
function labTarget(found: Members): Target {
    const [pull, issue] = ['merge_request', 'issue'].map((name) => {
        const written = maybe(found, name);
        const named = written === undefined ? undefined : members(written);
        return named === undefined
            ? undefined
            : {
                  number: number(named, 'iid'),
                  title: text(named, 'title'),
                  url: maybeText(named, 'url'),
              };
    });
    const [commit, snippet] = ['commit', 'snippet'].map((name) => {
        const written = maybe(found, name);
        const named = written === undefined ? undefined : members(written);
        return named === undefined
            ? undefined
            : {
                  ...(name === 'commit'
                      ? { sha: text(named, 'id') }
                      : { number: number(named, 'id') }),
                  title: maybeText(named, 'title'),
                  url: maybeText(named, 'url'),
              };
    });
    if (pull !== undefined) {
        return { ...pull, on: 'pull' };
    }
    if (issue !== undefined) {
        return { ...issue, on: 'issue' };
    }
    if (commit !== undefined) {
        return { ...commit, on: 'commit' };
    }
    return snippet === undefined ? { on: 'other' } : { ...snippet, on: 'snippet' };
}

/** What a comment's event holds of the comment. */
interface CommentedFields {
    readonly action: CommentAction;
    readonly comment: Comment;
    readonly confidential: boolean;
    readonly target: Target;
}

/**
 * A comment's event: GitHub's, Forgejo's and Gitea's `issue_comment`, GitHub's
 * `pull_request_review_comment` and `commit_comment`, and GitLab's `Note Hook` and `Confidential
 * Note Hook`.
 */
export class CommentEvent extends HappenedIn {
    readonly #of: CommentedFields;

    private constructor(source: RepositoryInfo, told: Told, fields: CommentedFields) {
        super(source, told);
        this.#of = fields;
    }

    /**
     * The comment event `forge` sent as `node`, named `name`.
     *
     * @internal
     */
    static read(forge: Forge, name: string, node: Node): CommentEvent {
        const found = members(node);
        if (forge === 'gitlab') {
            return CommentEvent.#lab(name, found);
        }
        const told = hubTold(forge, found);
        return new CommentEvent(hubRepository(forge, found), told, {
            action: actionOf(forge, told.said),
            comment: Comment.read(forge, needed(found, 'comment')),
            confidential: false,
            target: hubTarget(found),
        });
    }

    /**
     * The note's event GitLab sent as `found`, named `name`. Any one word that a note is not for
     * everyone is enough, so none of them left out tells others of it.
     */
    static #lab(name: string, found: Members): CommentEvent {
        const note = members(needed(found, 'object_attributes'));
        const said = maybeText(note, 'action') ?? '';
        const action = actionOf('gitlab', said);
        const actor = Account.maybe('gitlab', maybe(found, 'user'));
        const internal = flag(note, 'internal');
        const authored = action === 'created' || wrote(actor, maybeNumber(note, 'author_id'));
        const comment = Comment.of({
            id: number(note, 'id'),
            body: maybeText(note, 'note') ?? '',
            author: authored ? actor : undefined,
            url: maybeText(note, 'url'),
            created: hookAt(text(note, 'created_at')),
            updated: hookAtAny(maybeText(note, 'updated_at')),
            system: flag(note, 'system'),
        });
        return new CommentEvent(
            labProject(found),
            { said, actor },
            {
                action,
                comment,
                confidential:
                    [name, maybeText(found, 'event_type')].some(
                        (word) => word === CONFIDENTIAL_NOTE || word === CONFIDENTIAL_TYPE,
                    ) || internal,
                target: labTarget(found),
            },
        );
    }

    /** What it did to the comment. */
    action(): CommentAction {
        return this.#of.action;
    }

    /**
     * The comment, as it is after the event, or as it was where the event deleted it. GitLab's hook
     * names its author by an id, so its author is named only where they acted, as who wrote it did.
     */
    comment(): Comment {
        return this.#of.comment;
    }

    /**
     * Whether GitLab says that not everyone who may see the project may read it: an internal note,
     * or a note on a confidential issue. A caller that tells others of comments leaves it out.
     */
    confidential(): boolean {
        return this.#of.confidential;
    }

    /** What it is on. */
    on(): CommentOn {
        return this.#of.target.on;
    }

    /** The number of the issue or the pull request it is on, or the id of the snippet. */
    number(): number | undefined {
        return this.#of.target.number;
    }

    /** The title of what it is on, where that has one. */
    title(): string | undefined {
        return this.#of.target.title;
    }

    /** The web page of what it is on, where the forge names it. */
    targetUrl(): string | undefined {
        return this.#of.target.url;
    }

    /** The commit it is on, or that the lines it is on are of. */
    sha(): string | undefined {
        return this.#of.target.sha;
    }
}
