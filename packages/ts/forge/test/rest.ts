// The calls of a repository's tags, milestones, deployments, variables, runs, merge queue and
// alerts, and of an owner's repositories, packages and activity, with how each item they find is
// written, as `crates/lunarlight-forge/tests/vectors/rest.rs` writes them.

import { type Fields, fields, number, optional, text } from '../../tools/vectors.ts';
import {
    ALERT_TOOLS,
    Activity,
    Alert,
    type AlertTool,
    Deployment,
    DeploymentStatus,
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Listing,
    Milestone,
    OwnedRepository,
    type Owner,
    Package,
    QueueEntry,
    type Repository,
    type Step,
    Tag,
    type Tagging,
    Variable,
    VariableOptions,
} from '../src/index.ts';
import { account, info, propertiesWritten, time, whichOf } from './item.ts';

/** What a call of the rest of a repository may be named. */
export const REST_CALLS: readonly string[] = [
    'tags',
    'tag',
    'complete_tag',
    'confirm_tag',
    'milestones',
    'milestone',
    'deployments',
    'deployment_statuses',
    'variables',
    'variable',
    'create_variable',
    'update_variable',
    'delete_variable',
    'enqueue',
    'dequeue',
    'queue',
    'alerts',
    'packages',
    'package_versions',
    'activity',
    'repositories',
];

/** What a call of an owner's names: the owner, and a package's type and name. */
const OWNED = ['organization', 'user', 'kind', 'name'];

/** The owner `owned` names, on `asked`'s API, where it names one. */
function ownerOf(asked: Repository, owned: Fields): Owner | undefined {
    const [organization, user] = [optional(owned['organization']), optional(owned['user'])];
    if (organization !== undefined && user === undefined) {
        return asked.api().organization(organization);
    }
    if (organization === undefined && user !== undefined) {
        return asked.api().user(user);
    }
    if (organization === undefined && user === undefined) {
        return undefined;
    }
    throw new TypeError('an owner is an organization or a user');
}

/** The owner `owned` names, which a call of an owner's names. */
function namedOwner(asked: Repository, owned: Fields): Owner {
    const owner = ownerOf(asked, owned);
    if (owner === undefined) {
        throw new TypeError('the call names no owner');
    }
    return owner;
}

/** The tool `value` names, where it names one. */
function toolOf(value: unknown): AlertTool | undefined {
    const named = optional(value);
    if (named === undefined) {
        return undefined;
    }
    const tool = ALERT_TOOLS.find((one) => one === named);
    if (tool === undefined) {
        throw new TypeError(`no such tool: ${named}`);
    }
    return tool;
}

/** The first tag of a listing, completed or confirmed by `read`, or as it is where it needs none. */
class Completed implements Flow<Tag | undefined> {
    readonly #listing: Listing<Tag>;
    readonly #read: (tag: Tag) => Tagging | undefined;
    #reading: Tagging | undefined;

    constructor(repository: Repository, read: (tag: Tag) => Tagging | undefined) {
        this.#read = read;
        this.#listing = repository.tags();
    }

    start(): HttpRequest {
        this.#reading = undefined;
        return this.#listing.start();
    }

    answer(response: HttpResponse): Step<Tag | undefined> {
        if (this.#reading !== undefined) {
            return this.#reading.answer(response);
        }
        const step = this.#listing.answer(response);
        if (step.act === 'send') {
            return step;
        }
        const first = step.found?.items()[0];
        this.#reading = first === undefined ? undefined : this.#read(first);
        return this.#reading === undefined
            ? { act: 'done', found: first }
            : { act: 'send', request: this.#reading.start() };
    }
}

/** The flow the call `name` of the rest of a repository makes of `value`. */
export function restFlow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    switch (name) {
        case 'tags':
            fields(value, []);
            return asked.tags();
        case 'tag':
            return asked.tag(text(value));
        case 'complete_tag':
            fields(value, []);
            return new Completed(asked, (tag) => asked.completeTag(tag));
        case 'confirm_tag':
            fields(value, []);
            return new Completed(asked, (tag) => asked.confirmTag(tag));
        case 'milestones':
            return asked.milestones(whichOf(fields(value, ['which'])['which']));
        case 'milestone':
            return asked.milestone(number(value));
        case 'deployments':
            return asked.deployments(optional(fields(value, ['environment'])['environment']));
        case 'deployment_statuses':
            return asked.deploymentStatuses(number(value));
        case 'variables':
            fields(value, []);
            return asked.variables();
        case 'variable':
            return asked.variable(text(value));
        case 'create_variable':
        case 'update_variable': {
            const read = fields(value, ['name', 'value', 'masked', 'raw', 'protected']);
            const [called, held] = [text(read['name']), text(read['value'])];
            let options = new VariableOptions();
            if (read['masked'] === true) {
                options = options.masked();
            }
            if (read['raw'] === true) {
                options = options.raw();
            }
            if (read['protected'] === true) {
                options = options.protected();
            }
            return name === 'create_variable'
                ? asked.createVariable(called, held, options)
                : asked.updateVariable(called, held, options);
        }
        case 'delete_variable':
            return asked.deleteVariable(text(value));
        case 'enqueue': {
            const { number: pull, head } = fields(value, ['number', 'head']);
            return asked.enqueue(number(pull), text(head));
        }
        case 'dequeue':
            return asked.dequeue(number(value));
        case 'queue':
            return asked.queue(text(value));
        case 'alerts': {
            const { tool, which } = fields(value, ['tool', 'which']);
            return asked.alerts(whichOf(which), toolOf(tool));
        }
        case 'packages': {
            const owned = fields(value, OWNED);
            const kind = optional(owned['kind']);
            const owner = ownerOf(asked, owned);
            return owner === undefined ? asked.packages(kind) : owner.packages(kind);
        }
        case 'package_versions': {
            const owned = fields(value, [...OWNED, 'newest_first']);
            const kind = optional(owned['kind']) ?? '';
            const called = optional(owned['name']) ?? '';
            const versions = namedOwner(asked, owned).packageVersions(kind, called);
            return owned['newest_first'] === true ? versions.newestFirst() : versions;
        }
        case 'activity':
            return namedOwner(asked, fields(value, OWNED)).activity();
        case 'repositories': {
            const held = fields(value, ['organization', 'user', 'subgroups']);
            const listed = namedOwner(asked, held).repositories();
            return held['subgroups'] === true ? listed.withSubgroups() : listed;
        }
        default:
            throw new TypeError(`a call of the rest of a repository is not ${name}`);
    }
}

/** The repository a package is linked to, as a vector writes one, or `null`. */
function linkedTo(found: Package): unknown {
    const linked = found.linked();
    return linked === undefined ? null : info(linked);
}

/**
 * An item of the rest of a repository or an owner, as a vector writes it, or nothing where it is
 * none.
 */
export function restWritten(found: unknown): unknown {
    if (found instanceof Tag) {
        const { kind, id } = found.target();
        return {
            name: found.name(),
            target: { kind: kind === 'unsaid' ? null : kind, id },
            message: found.message() ?? null,
            created: time(found.created()),
            committed: time(found.committed()),
            object: found.object() ?? null,
            unconfirmed: found.unconfirmed(),
        };
    }
    if (found instanceof Milestone) {
        return {
            number: found.number(),
            id: found.id(),
            group: found.group() ?? null,
            title: found.title(),
            description: found.description() ?? null,
            state: found.state(),
            due: found.due() ?? null,
            open_issues: found.openIssues() ?? null,
            closed_issues: found.closedIssues() ?? null,
            url: found.url() ?? null,
            created: time(found.created()),
            updated: time(found.updated()),
            closed: time(found.closed()),
        };
    }
    if (found instanceof Deployment) {
        return {
            id: found.id(),
            environment: found.environment(),
            production: found.production(),
            tier: found.tier() ?? null,
            short_sha: found.shortSha() ?? null,
            commit_title: found.commitTitle() ?? null,
            ref: found.reference() ?? null,
            sha: found.sha() ?? null,
            task: found.task() ?? null,
            description: found.description() ?? null,
            creator: account(found.creator()),
            state: found.state() ?? null,
            said: found.said() ?? null,
            environment_url: found.environmentUrl() ?? null,
            log_url: found.logUrl() ?? null,
            created: time(found.created()),
            updated: time(found.updated()),
        };
    }
    if (found instanceof DeploymentStatus) {
        return {
            id: found.id(),
            state: found.state(),
            said: found.said(),
            description: found.description() ?? null,
            environment_url: found.environmentUrl() ?? null,
            log_url: found.logUrl() ?? null,
            creator: account(found.creator()),
            created: time(found.created()),
        };
    }
    if (found instanceof Variable) {
        return {
            name: found.name(),
            value: found.value() ?? null,
            created: time(found.created()),
            updated: time(found.updated()),
        };
    }
    if (found instanceof Alert) {
        return {
            tool: found.tool(),
            number: found.number(),
            state: found.state(),
            said: found.said(),
            severity: found.severity() ?? null,
            rule: found.rule() ?? null,
            summary: found.summary() ?? null,
            package: found.package() ?? null,
            ecosystem: found.ecosystem() ?? null,
            path: found.path() ?? null,
            resolution: found.resolution() ?? null,
            url: found.url(),
            repository: found.repository() ?? null,
            created: time(found.created()),
            confirmed: time(found.confirmed()),
            updated: time(found.updated()),
            closed: time(found.closed()),
        };
    }
    if (found instanceof Package) {
        return {
            id: found.id(),
            name: found.name(),
            kind: found.kind(),
            version: found.version() ?? null,
            tags: found.tags(),
            repository: found.repository() ?? null,
            repository_id: found.repositoryId() ?? null,
            linked: linkedTo(found),
            visibility: found.visibility() ?? null,
            url: found.url() ?? null,
            created: time(found.created()),
            updated: time(found.updated()),
        };
    }
    if (found instanceof OwnedRepository) {
        return {
            id: found.id(),
            name: found.name(),
            path: found.path(),
            description: found.description() ?? null,
            url: found.url(),
            visibility: found.visibility(),
            archived: found.archived(),
            fork: found.fork(),
            default_branch: found.defaultBranch() ?? null,
            topics: found.topics(),
            properties: propertiesWritten(found.properties()),
            template: found.template(),
            language: found.language() ?? null,
            created: time(found.created()),
            updated: time(found.updated()),
            pushed: time(found.pushed()),
        };
    }
    if (found instanceof QueueEntry) {
        return {
            number: found.number(),
            state: found.state(),
            said: found.said(),
            position: found.position() ?? null,
            queued: time(found.queued()),
            estimate: found.estimate() ?? null,
            by: account(found.by()),
            head: found.head() ?? null,
            url: found.url() ?? null,
        };
    }
    if (found instanceof Activity) {
        return {
            id: found.id(),
            said: found.said(),
            action: found.action() ?? null,
            actor: account(found.actor()),
            repository: found.repository() ?? null,
            repository_id: found.repositoryId() ?? null,
            ref: found.reference() ?? null,
            ref_kind: found.referenceKind() ?? null,
            created: time(found.created()),
        };
    }
    return undefined;
}
