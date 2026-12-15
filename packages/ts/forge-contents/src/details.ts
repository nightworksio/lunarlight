// One repository read whole: its name, path, visibility, topics and custom properties, its default
// branch, and how it may be merged.

import {
    Get,
    type Forge,
    type OwnerKind,
    type Repository,
    type Visibility,
} from '@nightworksio/lunarlight-forge';
import { get } from '@nightworksio/lunarlight-forge/family/ask';
import { utf8 } from '@nightworksio/lunarlight-forge/family/files';
import {
    type Members,
    flag,
    given,
    items,
    malformed,
    maybe,
    maybeFlag,
    maybeText,
    members,
    number,
    root,
    text,
    textIn,
    visibilityFlagged,
    visibilityNamed,
} from '@nightworksio/lunarlight-forge/family/read';

/** How a merge request may be squashed on GitLab, as its project says. */
export type SquashOption = 'never' | 'always' | 'default_on' | 'default_off';

/** Every option, in the order Rust lists them. */
export const SQUASH_OPTIONS: readonly SquashOption[] = [
    'never',
    'always',
    'default_on',
    'default_off',
];

/**
 * The option GitLab names `said`, where it is one read here: one GitLab adds is none, so it is
 * never read as allowing a squash it may not.
 */
function squashNamed(said: string | undefined): SquashOption | undefined {
    return SQUASH_OPTIONS.find((option) => option === said);
}

/** What a repository's ways of merging hold. */
interface MergeFields {
    readonly merge: boolean | undefined;
    readonly squash: boolean | undefined;
    readonly rebase: boolean | undefined;
    readonly fastForward: boolean | undefined;
    readonly squashOption: SquashOption | undefined;
}

/**
 * The ways a repository lets a pull request be merged, each where the forge says: GitHub says them
 * only to a token that may push to it.
 */
export class MergeMethods {
    readonly #of: MergeFields;

    private constructor(of: MergeFields) {
        this.#of = of;
    }

    /** @internal */
    static of(of: MergeFields): MergeMethods {
        return new MergeMethods(of);
    }

    /**
     * Whether it may be merged by a merge commit: GitHub's `allow_merge_commit`, Forgejo's
     * `allow_merge_commits`, and GitLab's `merge_method` of `merge`.
     */
    merge(): boolean | undefined {
        return this.#of.merge;
    }

    /**
     * Whether it may be squashed: GitHub's and Forgejo's `allow_squash_merge`, and on GitLab a
     * `squash_option` other than `never`.
     */
    squash(): boolean | undefined {
        return this.#of.squash;
    }

    /**
     * Whether it may be rebased: GitHub's `allow_rebase_merge`, Forgejo's `allow_rebase`, and
     * GitLab's `merge_method` of `rebase_merge`, a merge commit over a branch rebased first.
     */
    rebase(): boolean | undefined {
        return this.#of.rebase;
    }

    /**
     * Whether it may only be merged where it moves the base forward: Forgejo's
     * `allow_fast_forward_only_merge`, and GitLab's `merge_method` of `ff`. GitHub has no such
     * method, and says nothing.
     */
    fastForward(): boolean | undefined {
        return this.#of.fastForward;
    }

    /** How a merge request is squashed, on GitLab. */
    squashOption(): SquashOption | undefined {
        return this.#of.squashOption;
    }
}

/** A GitLab project's merge trains. */
export class MergeTrains {
    readonly #enabled: boolean;
    readonly #enforced: boolean;

    /** @internal */
    constructor(enabled: boolean, enforced: boolean) {
        this.#enabled = enabled;
        this.#enforced = enforced;
    }

    /** Whether its merge requests are merged through a train. */
    enabled(): boolean {
        return this.#enabled;
    }

    /**
     * Whether a merge request must go through the train: a `merge_train_enforcement` of
     * `enforce_for_all_users` or `enforce_with_owner_override`, which means nothing where trains
     * are off.
     */
    enforced(): boolean {
        return this.#enforced;
    }
}

/** The enforcements of GitLab's merge trains that hold every merge request to the train. */
const ENFORCED = ['enforce_for_all_users', 'enforce_with_owner_override'];

/** What a repository read whole holds. */
interface DetailsFields {
    readonly id: number;
    readonly name: string;
    readonly path: string;
    readonly url: string;
    readonly visibility: Visibility;
    readonly topics: readonly string[];
    readonly properties: readonly (readonly [string, readonly string[]])[];
    readonly archived: boolean;
    readonly fork: boolean;
    readonly template: boolean;
    readonly defaultBranch: string | undefined;
    readonly ownerKind: OwnerKind | undefined;
    readonly merge: MergeMethods;
    readonly mergeTrains: MergeTrains | undefined;
    readonly pipelineMustSucceed: boolean | undefined;
}

/** One repository, as its forge describes it whole. */
export class Details {
    readonly #of: DetailsFields;

    private constructor(of: DetailsFields) {
        this.#of = of;
    }

    /** @internal */
    static of(of: DetailsFields): Details {
        return new Details(of);
    }

    /**
     * Its id on the forge, which stays the same where it is renamed or moved; on GitLab the
     * project's number, which names it to `Api.project`.
     */
    id(): number {
        return this.#of.id;
    }

    /**
     * Its own name, the last of its path: on GitLab the project's path, and not its name, which
     * may hold spaces.
     */
    name(): string {
        return this.#of.name;
    }

    /** Its full path, which names it to `Api.repository`. */
    path(): string {
        return this.#of.path;
    }

    /** Its web page. */
    url(): string {
        return this.#of.url;
    }

    /** Who may see it: private where the forge does not say, so it is never read as more open than it is. */
    visibility(): Visibility {
        return this.#of.visibility;
    }

    /** Its topics, in the order the forge lists them. */
    topics(): readonly string[] {
        return this.#of.topics;
    }

    /**
     * The custom properties GitHub sets on it, each with its values, in the order of their names:
     * one GitHub leaves unset is left out. GitLab and Forgejo have none.
     */
    properties(): readonly (readonly [string, readonly string[]])[] {
        return this.#of.properties;
    }

    /** Whether it is archived, and takes no more changes. */
    archived(): boolean {
        return this.#of.archived;
    }

    /**
     * Whether it is a fork of another. GitLab names the project a fork was made from only where
     * the token may see it, so a fork of one it may not see is read as none.
     */
    fork(): boolean {
        return this.#of.fork;
    }

    /** Whether it is a template others are made from. Never on GitLab, whose projects are not. */
    template(): boolean {
        return this.#of.template;
    }

    /** Its default branch, where it has one: an empty repository has none. */
    defaultBranch(): string | undefined {
        return this.#of.defaultBranch;
    }

    /**
     * Which kind of owner holds it: GitHub's owner's `type` and GitLab's namespace's `kind`.
     * Forgejo names an organization as it does a user, and says nothing.
     */
    ownerKind(): OwnerKind | undefined {
        return this.#of.ownerKind;
    }

    /** The ways it lets a pull request be merged. */
    merge(): MergeMethods {
        return this.#of.merge;
    }

    /** Its merge trains, on GitLab, where GitLab says, as it does on a tier that has them. */
    mergeTrains(): MergeTrains | undefined {
        return this.#of.mergeTrains;
    }

    /** Whether a merge request is merged only where its pipeline succeeded, on GitLab. */
    pipelineMustSucceed(): boolean | undefined {
        return this.#of.pipelineMustSucceed;
    }
}

/** The list of texts `name` of `found` holds, and none where it is not written or is `null`. */
function textsOf(found: Members, name: string): string[] {
    const member = maybe(found, name);
    return member === undefined ? [] : items(member).map(textIn);
}

/** `name`'s UTF-8, each byte one code unit, so texts compare as their bytes do. */
function bytesOf(name: string): string {
    return String.fromCharCode(...utf8(name));
}

/** How `a` and `b` are ordered by their UTF-8 bytes, as the Rust crate orders names. */
function byBytes(a: string, b: string): number {
    const left = bytesOf(a);
    const right = bytesOf(b);
    return Number(left > right) - Number(left < right);
}

/**
 * Each custom property GitHub's `custom_properties` sets, with its values, by name: one text, or
 * several for a property of several choices; one GitHub leaves unset, `null`, is left out.
 */
function propertiesOf(found: Members): (readonly [string, readonly string[]])[] {
    const node = maybe(found, 'custom_properties');
    if (node === undefined) {
        return [];
    }
    const read = members(node);
    const set: (readonly [string, readonly string[]])[] = [];
    for (const name of node.children.map((child) => child.name())) {
        const value = maybe(read, name);
        if (value === undefined) {
            continue;
        }
        if (value.kind === 'string') {
            set.push([name, [textIn(value)]]);
        } else if (value.kind === 'array') {
            set.push([name, items(value).map(textIn)]);
        } else {
            throw malformed();
        }
    }
    return set.sort(([a], [b]) => byBytes(a, b));
}

/** The kind of owner GitHub's owner's `type` names. */
const HUB_KINDS: ReadonlyMap<string, OwnerKind> = new Map([
    ['Organization', 'organization'],
    ['User', 'user'],
]);

/** The kind of owner GitLab's namespace's `kind` names. */
const LAB_KINDS: ReadonlyMap<string, OwnerKind> = new Map([
    ['group', 'organization'],
    ['user', 'user'],
]);

/** The kind of owner `kinds` says `said` names, where it names one. */
function kindOf(
    kinds: ReadonlyMap<string, OwnerKind>,
    said: string | undefined,
): OwnerKind | undefined {
    return said === undefined ? undefined : kinds.get(said);
}

/** A repository, as GitHub and Forgejo describe it, with what each names of how it is merged. */
function hubDetails(forge: Forge, found: Members): Details {
    const owner = maybe(found, 'owner');
    const read = {
        visibility: maybeText(found, 'visibility'),
        kind: owner === undefined ? undefined : maybeText(members(owner), 'type'),
        id: number(found, 'id'),
        name: text(found, 'name'),
        path: text(found, 'full_name'),
        url: text(found, 'html_url'),
        private: maybeFlag(found, 'private'),
        internal: flag(found, 'internal'),
        topics: textsOf(found, 'topics'),
        properties: propertiesOf(found),
        archived: flag(found, 'archived'),
        fork: flag(found, 'fork'),
        template: maybeFlag(found, 'is_template') ?? maybeFlag(found, 'template') ?? false,
        defaultBranch: given(maybeText(found, 'default_branch')),
        allowMergeCommit: maybeFlag(found, 'allow_merge_commit'),
        allowMergeCommits: maybeFlag(found, 'allow_merge_commits'),
        allowSquash: maybeFlag(found, 'allow_squash_merge'),
        allowRebaseMerge: maybeFlag(found, 'allow_rebase_merge'),
        allowRebase: maybeFlag(found, 'allow_rebase'),
        allowFastForward: maybeFlag(found, 'allow_fast_forward_only_merge'),
    };
    const hub = forge === 'github';
    // GitHub names who may see it; Forgejo flags it, as GitHub does too, where it names nothing.
    const said = hub ? read.visibility : undefined;
    return Details.of({
        ...read,
        visibility:
            said === undefined
                ? visibilityFlagged(read.private, read.internal)
                : visibilityNamed(said),
        ownerKind: hub ? kindOf(HUB_KINDS, read.kind) : undefined,
        merge: MergeMethods.of({
            merge: hub ? read.allowMergeCommit : read.allowMergeCommits,
            squash: read.allowSquash,
            rebase: hub ? read.allowRebaseMerge : read.allowRebase,
            fastForward: hub ? undefined : read.allowFastForward,
            squashOption: undefined,
        }),
        mergeTrains: undefined,
        pipelineMustSucceed: undefined,
    });
}

/** The merge methods GitLab names known, of which `method` is the one a project takes. */
const METHODS = ['merge', 'rebase_merge', 'ff'];

/** A project, as GitLab describes it. */
function labDetails(found: Members): Details {
    const method = maybeText(found, 'merge_method');
    const known = METHODS.includes(method ?? '');
    const is = (name: string): boolean | undefined => (known ? method === name : undefined);
    const squashOption = squashNamed(maybeText(found, 'squash_option'));
    const trains = maybeFlag(found, 'merge_trains_enabled');
    const enforced = ENFORCED.includes(maybeText(found, 'merge_train_enforcement') ?? '');
    const namespace = maybe(found, 'namespace');
    const kind = namespace === undefined ? undefined : maybeText(members(namespace), 'kind');
    const visibility = maybeText(found, 'visibility');
    return Details.of({
        id: number(found, 'id'),
        name: text(found, 'path'),
        path: text(found, 'path_with_namespace'),
        url: text(found, 'web_url'),
        visibility: visibility === undefined ? 'private' : visibilityNamed(visibility),
        topics: textsOf(found, 'topics'),
        properties: [],
        archived: flag(found, 'archived'),
        fork: maybe(found, 'forked_from_project') !== undefined,
        template: false,
        defaultBranch: given(maybeText(found, 'default_branch')),
        ownerKind: kindOf(LAB_KINDS, kind),
        merge: MergeMethods.of({
            merge: is('merge'),
            squash: squashOption === undefined ? undefined : squashOption !== 'never',
            rebase: is('rebase_merge'),
            fastForward: is('ff'),
            squashOption,
        }),
        mergeTrains: trains === undefined ? undefined : new MergeTrains(trains, enforced),
        pipelineMustSucceed: maybeFlag(found, 'only_allow_merge_if_pipeline_succeeds'),
    });
}

/** The repository `forge` answered with. */
function one(forge: Forge, body: string): Details {
    const found = members(root(body));
    return forge === 'gitlab' ? labDetails(found) : hubDetails(forge, found);
}

/**
 * The flow that reads `repository` whole: who may see it, its topics, its custom properties, its
 * default branch and how it may be merged; or nothing where there is no such repository, or none
 * the token is shown.
 */
export function details(repository: Repository): Get<Details> {
    return new Get(repository.forge(), get(repository, ''), one);
}
