// A repository's and an owner's webhooks and GitLab's integrations, listed and made, a hook's
// secret held as one.
//
// Where a hook delivers is held as a secret too, as a chat's incoming webhook is reached by its
// URL alone and the URL is its credential: nothing prints it. GitHub and Forgejo list each hook's
// events by their own names; GitLab writes a flag for each kind of event, which is read as the
// name of each flag that is on.

import { append, byUnits, utf8 } from '@nightworksio/lunarlight-shared';
import {
    Create,
    type Forge,
    ForgeError,
    Get,
    Listing,
    Owner,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import {
    type SentMembers,
    bodyOf,
    get,
    githubAlone,
    numbered,
} from '@nightworksio/lunarlight-forge/family/ask';
import { type Page, pageSize, sizedBy } from '@nightworksio/lunarlight-forge/family/listing';
import {
    type Members,
    given,
    items,
    malformed,
    maybe,
    maybeFlag,
    maybeNumber,
    maybeText,
    members,
    number,
    root,
    text,
    texts,
} from '@nightworksio/lunarlight-forge/family/read';
import { Secret, inspectedAs } from '@nightworksio/lunarlight-secret';

/** A node of an answer's JSON, as the core's readers read it. */
type Node = ReturnType<typeof root>;

/** What GitLab names each of its flags of an event after. */
const GITLAB_EVENTS = '_events';

/** What GitLab writes of a hook that delivers. */
const EXECUTABLE = 'executable';

/** What a made hook's payloads are sent as on GitHub and Forgejo. */
const CONTENT_TYPE = 'json';

/**
 * The kind of hook made on Forgejo: Gitea's, which Forgejo makes too, so one made on either is
 * signed alike.
 */
const FORGEJO_KIND = 'gitea';

/** The kind of a Forgejo hook that writes to a Matrix room. */
const MATRIX = 'matrix';

/**
 * The room of a Matrix server a Forgejo hook writes to: the homeserver's URL, and the room's id as it
 * was given. The token it writes with is a header Forgejo lists beside it, which is not read.
 */
export interface MatrixRoom {
    readonly homeserver: string;
    readonly room: string;
}

/** What a hook holds. */
interface HookFields {
    readonly id: number;
    readonly url: Secret | undefined;
    readonly events: readonly string[];
    readonly active: boolean | undefined;
    readonly masked: readonly string[];
    readonly kind: string | undefined;
    readonly matrix: MatrixRoom | undefined;
}

/** A webhook of a repository or an owner. */
export class Hook {
    readonly #of: HookFields;

    private constructor(fields: HookFields) {
        this.#of = fields;
    }

    /** @internal */
    static of(fields: HookFields): Hook {
        return new Hook(fields);
    }

    /** Its id. */
    id(): number {
        return this.#of.id;
    }

    /**
     * Where it delivers, held as a secret, where the forge says. It is not whole where
     * {@link Hook.masked} names any part of it.
     */
    url(): Secret | undefined {
        return this.#of.url;
    }

    /**
     * The names of the parts of its URL GitLab masks, its `url_variables`: each stands in the URL as
     * its name in braces, such as `{token}`, and GitLab never says its value. A hook with any cannot
     * be made again elsewhere by its URL, which has to be asked of whoever holds it.
     */
    masked(): readonly string[] {
        return this.#of.masked;
    }

    /**
     * What it writes to, by Forgejo's own name: `forgejo` or `gitea` for a webhook, or a service
     * whose own form it writes, such as `slack` or `matrix`. The other forges name none.
     */
    kind(): string | undefined {
        return this.#of.kind;
    }

    /**
     * The Matrix room it writes to, where it is a Forgejo hook of that kind and Forgejo names both
     * the homeserver and the room.
     */
    matrix(): MatrixRoom | undefined {
        return this.#of.matrix;
    }

    /**
     * The events it is sent, by the forge's own names: GitHub's and Forgejo's as they list them,
     * and each of GitLab's flags that is on, such as `push_events`, in the order of their names.
     */
    events(): readonly string[] {
        return this.#of.events;
    }

    /**
     * Whether it delivers, where the forge says: GitHub's and Forgejo's `active`, and GitLab's
     * where it says whether it disabled the hook after its deliveries failed.
     */
    active(): boolean | undefined {
        return this.#of.active;
    }
}

/** What a GitLab integration holds. */
interface IntegrationFields {
    readonly id: number | undefined;
    readonly slug: string;
    readonly title: string;
    readonly active: boolean;
    readonly events: readonly string[];
}

/**
 * A GitLab integration of a project: a service it is joined to, such as a chat's, set up by its
 * slug.
 */
export class Integration {
    readonly #of: IntegrationFields;

    private constructor(fields: IntegrationFields) {
        this.#of = fields;
    }

    /** @internal */
    static of(fields: IntegrationFields): Integration {
        return new Integration(fields);
    }

    /** Its id, where GitLab names one: an integration never set up has none. */
    id(): number | undefined {
        return this.#of.id;
    }

    /** Its slug, which names the service, such as `slack`. */
    slug(): string {
        return this.#of.slug;
    }

    /** Its title, as GitLab shows it. */
    title(): string {
        return this.#of.title;
    }

    /** Whether it is on. */
    active(): boolean {
        return this.#of.active;
    }

    /** Each of its flags of an event that is on, by GitLab's name, in the order of their names. */
    events(): readonly string[] {
        return this.#of.events;
    }
}

/** How a GitHub repository's hook is configured, which its listing shows in part. */
export class HookConfig {
    readonly #url: Secret | undefined;
    readonly #contentType: string | undefined;

    private constructor(url: Secret | undefined, contentType: string | undefined) {
        this.#url = url;
        this.#contentType = contentType;
    }

    /** @internal */
    static of(url: Secret | undefined, contentType: string | undefined): HookConfig {
        return new HookConfig(url, contentType);
    }

    /** Where it delivers, held as a secret, where GitHub says. */
    url(): Secret | undefined {
        return this.#url;
    }

    /** What its payloads are sent as, `json` or `form`, where GitHub says. */
    contentType(): string | undefined {
        return this.#contentType;
    }
}

/**
 * A kind of event a hook is made to be sent, each forge's own names for it sent in its place: a
 * push to a branch; a tag pushed, which GitHub and Forgejo send as a push; a release; a pipeline or
 * a workflow run; a security tool's alert; a pull request or a merge request; an issue; a
 * confidential issue, GitLab's; a milestone; and a deployment.
 */
export type HookEvent =
    | 'push'
    | 'tag'
    | 'release'
    | 'pipeline'
    | 'vulnerability'
    | 'merge_request'
    | 'issue'
    | 'confidential_issue'
    | 'milestone'
    | 'deployment';

/** Every kind, in the order Rust lists them. */
export const HOOK_EVENTS: readonly HookEvent[] = [
    'push',
    'tag',
    'release',
    'pipeline',
    'vulnerability',
    'merge_request',
    'issue',
    'confidential_issue',
    'milestone',
    'deployment',
];

/** The flag GitLab turns `event` on by. */
function gitlabFlag(event: HookEvent): string {
    switch (event) {
        case 'tag':
            return 'tag_push_events';
        case 'release':
            return 'releases_events';
        case 'merge_request':
            return 'merge_requests_events';
        case 'issue':
            return 'issues_events';
        case 'confidential_issue':
            return 'confidential_issues_events';
        default:
            return `${event}_events`;
    }
}

/**
 * The events GitHub or Forgejo sends `event` as: none where the forge has no such event, as Forgejo
 * names its runs' events by their outcome in words that differ between its versions, and neither
 * has confidential issues.
 */
function named(event: HookEvent, forge: Forge): readonly string[] {
    switch (event) {
        case 'push':
        case 'tag':
            return ['push'];
        case 'release':
            return ['release'];
        case 'merge_request':
            return ['pull_request'];
        case 'issue':
            return ['issues'];
        default:
            return forge === 'github' ? githubOnly(event) : [];
    }
}

/** The events GitHub alone sends `event` as. */
function githubOnly(event: HookEvent): readonly string[] {
    switch (event) {
        case 'pipeline':
            return ['workflow_run'];
        case 'vulnerability':
            return ['code_scanning_alert', 'dependabot_alert', 'secret_scanning_alert'];
        case 'milestone':
            return ['milestone'];
        case 'deployment':
            return ['deployment', 'deployment_status'];
        default:
            return [];
    }
}

/**
 * A webhook to make: where it delivers, the secret each delivery is signed with, and the events it
 * is sent. Its JSON and what Node's inspector prints show where it delivers by its length alone, as
 * the URL may be a chat's credential, and its secret's redaction; its secret is exposed only in the
 * body a forge is sent, itself a `Secret`.
 */
export class NewHook {
    readonly #url: string;
    readonly #secret: Secret;
    readonly #events: readonly HookEvent[];

    /**
     * A hook delivering to `url`, each delivery signed with `secret`, as
     * `@nightworksio/lunarlight-webhook` checks one, sent `events`.
     */
    constructor(url: string, secret: Secret, events: readonly HookEvent[]) {
        this.#url = url;
        this.#secret = secret;
        this.#events = [...events];
    }

    /** Where it delivers. */
    url(): string {
        return this.#url;
    }

    /** The secret each delivery is signed with. */
    secret(): Secret {
        return this.#secret;
    }

    /** The events it is sent. */
    events(): readonly HookEvent[] {
        return this.#events;
    }

    /**
     * The body `forge` makes it from.
     *
     * @throws {ForgeError} `empty` where it names no URL, no secret or no event; and `unsupported`
     *   where an event is one the forge has no word for
     *
     * @internal
     */
    body(forge: Forge): SentMembers {
        const secret = this.#secret.expose();
        if (this.#url === '' || secret === '' || this.#events.length === 0) {
            throw new ForgeError('empty');
        }
        if (forge === 'gitlab') {
            const flags: Record<string, boolean> = {};
            for (const event of HOOK_EVENTS) {
                flags[gitlabFlag(event)] = this.#events.includes(event);
            }
            return { url: this.#url, token: secret, ...flags };
        }
        const sent: string[] = [];
        for (const event of HOOK_EVENTS.filter((one) => this.#events.includes(one))) {
            const words = named(event, forge);
            if (words.length === 0) {
                throw new ForgeError('unsupported');
            }
            append(
                sent,
                words.filter((word) => !sent.includes(word)),
            );
        }
        const config = { url: this.#url, content_type: CONTENT_TYPE, secret };
        const kind = forge === 'forgejo' ? { type: FORGEJO_KIND } : { name: 'web' };
        return { ...kind, active: true, events: sent, config };
    }

    /**
     * Where it delivers by its length alone, its secret's redaction and its events: its JSON, and
     * what Node's inspector prints.
     */
    toJSON(): {
        readonly url: string;
        readonly secret: string;
        readonly events: readonly HookEvent[];
    } {
        return {
            url: `${String(utf8(this.#url).length)} bytes`,
            secret: this.#secret.redacted(),
            events: this.#events,
        };
    }
}

inspectedAs(NewHook, 'NewHook', (one) => one.toJSON());

/** The Matrix room `found`, a Forgejo hook of that kind, writes to, where it names one. */
function matrixOf(found: Members): MatrixRoom | undefined {
    const metadata = maybe(found, 'metadata');
    if (metadata === undefined) {
        return undefined;
    }
    const said = members(metadata);
    const homeserver = given(maybeText(said, 'homeserver_url'));
    const room = given(maybeText(said, 'room_id'));
    return homeserver === undefined || room === undefined ? undefined : { homeserver, room };
}

/**
 * The hook `found` is, as `forge`, GitHub or Forgejo, writes one: Forgejo names where it delivers
 * beside its `config` too, which it deprecates, and the kind of hook; GitHub's `url` is the hook's
 * own in its API, and its `type` whose it is.
 */
function hubHook(forge: Forge, found: Members): Hook {
    const config = maybe(found, 'config');
    const configured = config === undefined ? undefined : maybeText(members(config), 'url');
    const beside = maybeText(found, 'url');
    const type = maybeText(found, 'type');
    const forgejo = forge === 'forgejo';
    const url = configured ?? (forgejo ? beside : undefined);
    const kind = forgejo ? type : undefined;
    return Hook.of({
        id: number(found, 'id'),
        url: url === undefined ? undefined : Secret.of(url),
        events: texts(found, 'events'),
        active: maybeFlag(found, 'active'),
        masked: [],
        kind,
        matrix: kind === MATRIX ? matrixOf(found) : undefined,
    });
}

/**
 * The name of each of `node`'s flags of an event that is on, in the order of their names: `node`
 * a hook or an integration as GitLab writes one.
 *
 * @throws {ForgeError} `malformed` where a flag is not true or false
 */
function flagged(node: Node): string[] {
    const events: string[] = [];
    for (const member of node.children) {
        const name = member.name();
        if (!name.endsWith(GITLAB_EVENTS)) {
            continue;
        }
        if (member.said === true) {
            events.push(name);
        } else if (member.said !== false && member.kind !== 'null') {
            throw malformed();
        }
    }
    // The names are ASCII, so the order of their units of UTF-16 is that of their bytes.
    return events.sort(byUnits);
}

/** The hook `node` is, as GitLab writes one. */
function labHook(node: Node): Hook {
    const found = members(node);
    const events = flagged(node);
    const url = maybeText(found, 'url');
    const status = maybeText(found, 'alert_status');
    const variables = maybe(found, 'url_variables');
    const masked =
        variables === undefined
            ? []
            : items(variables).map((variable) => text(members(variable), 'key'));
    const id = maybeNumber(found, 'id');
    if (id === undefined) {
        throw malformed();
    }
    return Hook.of({
        id,
        url: url === undefined ? undefined : Secret.of(url),
        events,
        active: status === undefined ? undefined : status === EXECUTABLE,
        masked,
        kind: undefined,
        matrix: undefined,
    });
}

/** The hooks one page of `forge`'s lists, and how many. */
function hooksPage(forge: Forge, body: string): Page<Hook> {
    const listed = items(root(body));
    const read = listed.map((node) =>
        forge === 'gitlab' ? labHook(node) : hubHook(forge, members(node)),
    );
    return [read, listed.length];
}

/** The hook `forge` answered with. */
function one(forge: Forge, body: string): Hook {
    const node = root(body);
    return forge === 'gitlab' ? labHook(node) : hubHook(forge, members(node));
}

/** The integrations one page of GitLab's lists, and how many. */
function integrationsPage(_: Forge, body: string): Page<Integration> {
    const listed = items(root(body)).map((node) => {
        const found = members(node);
        const events = flagged(node);
        const slug = maybeText(found, 'slug');
        const title = maybeText(found, 'title');
        const id = maybeNumber(found, 'id');
        const active = maybeFlag(found, 'active') ?? false;
        if (slug === undefined || title === undefined) {
            throw malformed();
        }
        return Integration.of({ id, slug, title, active, events });
    });
    return [listed, listed.length];
}

/** The configuration GitHub answered with. */
function config(_: Forge, body: string): HookConfig {
    const found = members(root(body));
    const url = maybeText(found, 'url');
    return HookConfig.of(
        url === undefined ? undefined : Secret.of(url),
        maybeText(found, 'content_type'),
    );
}

/** The query a listing of `repository`'s hooks or integrations asks with. */
function hooksQuery(repository: Repository): string {
    return `?${sizedBy(repository.forge())}=${String(pageSize(repository.api()))}`;
}

/**
 * The flow that lists the webhooks of `below`, a repository, or an owner: an organization's on
 * GitHub and Forgejo, and a group's on GitLab, each with where it delivers held as a secret.
 *
 * @throws {ForgeError} `unsupported` for a user, whose hooks no forge lists to another
 */
export function hooks(below: Repository | Owner): Listing<Hook> {
    const api = below.api();
    if (!(below instanceof Owner)) {
        return new Listing(api, `${below.url()}/hooks${hooksQuery(below)}`, hooksPage);
    }
    if (below.kind() !== 'organization') {
        throw new ForgeError('unsupported');
    }
    const first = `${below.url()}/hooks?${sizedBy(below.forge())}=${String(pageSize(api))}`;
    return new Listing(api, first, hooksPage);
}

/**
 * The flow that lists `repository`'s GitLab integrations, each a service it may be joined to,
 * whether it is or not.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, which have none
 */
export function integrations(repository: Repository): Listing<Integration> {
    if (repository.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    const first = `${repository.url()}/integrations${hooksQuery(repository)}`;
    return new Listing(repository.api(), first, integrationsPage);
}

/**
 * The flow that reads how `repository`'s GitHub hook `id` is configured, which its listing shows in
 * part: it, or nothing where there is no such hook.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, whose listing shows a hook whole; and
 *   `bad_name` where `id` is no whole number of none or more, or larger than `MOST_NUMBER`
 */
export function hookConfig(repository: Repository, id: number): Get<HookConfig> {
    githubAlone(repository.forge());
    return new Get('github', get(repository, `/hooks/${numbered(id)}/config`), config);
}

/**
 * The flow that makes the webhook `made` names on `repository`, which each forge signs each
 * delivery of with its secret, sent as a `Secret` body: the hook the forge made. GitLab is sent a
 * flag for each of its kinds of event, those not asked for off, as it sends pushes unless told not
 * to. Its request is not said to be repeatable: sent twice, it makes two.
 *
 * @throws {ForgeError} as `NewHook`'s body is refused: `empty` where it names no URL, no secret or
 *   no event, and `unsupported` where an event is one the forge has no word for
 */
export function createHook(repository: Repository, made: NewHook): Create<Hook> {
    const forge = repository.forge();
    const body = Secret.of(bodyOf(made.body(forge)));
    const request = repository.api().request('POST', `${repository.url()}/hooks`, body);
    return new Create(forge, request, one);
}
