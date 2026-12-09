// What this package answers for a vector of `vectors/forge/`, whose shapes are written at the head
// of `crates/lunarlight-forge/tests/vectors.rs`. What a case does is named by its first directory,
// which `cases.ts` hands over as `kind`.

import { exposedBody } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    type Account,
    Api,
    Comment,
    Commit,
    type Flow,
    type HttpResponse,
    Issue,
    Limits,
    Listed,
    Moment,
    NewIssue,
    NewPull,
    NewRelease,
    type Person,
    PullRequest,
    Release,
    type Repository,
    Token,
    type Which,
    forgeNamed,
} from '../src/index.ts';

/** What this package answers for `input`, by what it does. */
export function answer(input: Fields): unknown {
    const read = fields(input, INPUTS);
    switch (read['kind']) {
        case 'repository':
            return { url: repository(read, 'path').url() };
        case 'request':
            return request(read);
        case 'answer':
            return answered(read);
        case 'pages':
            return pages(read);
        default:
            throw new TypeError(`no kind of case ${String(read['kind'])}`);
    }
}

/** What an input may hold. */
const INPUTS = [
    'kind',
    'forge',
    'api',
    'http',
    'path',
    'project',
    'repository',
    'token',
    'agent',
    'page',
    'items',
    'pages',
    'call',
    'status',
    'headers',
    'body',
    'answers',
];

/** What a call may be named. */
const CALLS = [
    'issues',
    'pulls',
    'commits',
    'releases',
    'issue',
    'pull',
    'commit',
    'release',
    'open_issue',
    'open_pull',
    'publish',
    'comment_on_issue',
    'comment_on_pull',
];

/** `value` as a number. */
function number(value: unknown): number {
    if (typeof value !== 'number') {
        throw new TypeError(`${JSON.stringify(value)} is no number`);
    }
    return value;
}

/** The API the input names, with its limits, its agent and its token. */
function api(input: Fields): Api {
    const forge = forgeNamed(text(input['forge']));
    if (forge === undefined) {
        throw new TypeError('no such forge');
    }
    const base = optional(input['api']);
    let chosen: Api;
    if (base === undefined) {
        chosen =
            forge === 'github' ? Api.github() : forge === 'gitlab' ? Api.gitlab() : Api.codeberg();
    } else {
        chosen = input['http'] === true ? Api.atAllowingHttp(forge, base) : Api.at(forge, base);
    }
    let limits = new Limits();
    if (input['page'] !== undefined) {
        limits = limits.page(number(input['page']));
    }
    if (input['items'] !== undefined) {
        limits = limits.items(number(input['items']));
    }
    if (input['pages'] !== undefined) {
        limits = limits.pages(number(input['pages']));
    }
    chosen = chosen.limits(limits);
    const agent = optional(input['agent']);
    if (agent !== undefined) {
        chosen = chosen.identified(agent);
    }
    if (input['token'] !== undefined) {
        const { access, job } = fields(input['token'], ['access', 'job']);
        const token =
            access === undefined
                ? Token.job(Secret.of(optional(job) ?? ''))
                : Token.access(Secret.of(text(access)));
        chosen = chosen.token(token);
    }
    return chosen;
}

/** The repository the input names, by `named`, or the project it numbers. */
function repository(input: Fields, named: string): Repository {
    const chosen = api(input);
    return input['project'] === undefined
        ? chosen.repository(optional(input[named]) ?? 'acme/app')
        : chosen.project(number(input['project']));
}

/** The first request the call asks for, as a vector writes it. */
function request(input: Fields): unknown {
    const asked = flow(repository(input, 'repository'), input['call']).start();
    const body = exposedBody(asked);
    return {
        method: asked.method,
        url: asked.url.expose(),
        headers: asked.headers.map(([name, value]) => `${name}: ${value.expose()}`),
        body: body === undefined ? null : (JSON.parse(body) as unknown),
    };
}

/** What the call finds in the one answer the input holds. */
function answered(input: Fields): unknown {
    const asked = repository(input, 'repository');
    const response: HttpResponse = {
        status: number(input['status']),
        headers: list(input['headers']).map((pair) => {
            const [name, value] = list(pair).map(text);
            return [name ?? '', value ?? ''] as const;
        }),
        body: input['body'] === null ? null : text(input['body']),
    };
    return driven(flow(asked, input['call']), [response]).found;
}

/** What a listing finds in the pages the input holds, and the URL of each page it asked for. */
function pages(input: Fields): unknown {
    const asked = repository(input, 'repository');
    const responses = list(input['answers']).map((page): HttpResponse => {
        const { status, link, body } = fields(page, ['status', 'link', 'body']);
        const named = optional(link);
        return {
            status: number(status),
            headers: named === undefined ? [] : [['Link', named]],
            body: text(body),
        };
    });
    const { found, asked: urls } = driven(flow(asked, input['call']), responses);
    const listing = (found ?? { found: null, whole: null }) as Fields;
    return { found: listing['found'] ?? null, whole: listing['whole'] ?? null, asked: urls };
}

/** What `flow` makes of `answers`, written as a vector writes it, and the URL of each request it asked for. */
function driven(
    asking: Flow<unknown>,
    answers: readonly HttpResponse[],
): { readonly found: unknown; readonly asked: string[] } {
    const asked = [asking.start().url.expose()];
    for (const response of answers) {
        const step = asking.answer(response);
        if (step.act === 'done') {
            return { found: written(step.found), asked };
        }
        asked.push(step.request.url.expose());
    }
    throw new Error('the flow asked for more than was answered');
}

/** The flow the call names. */
function flow(asked: Repository, call: unknown): Flow<unknown> {
    const named = CALLS.filter((name) => name in fields(call, CALLS));
    if (named.length !== 1) {
        throw new TypeError('a call is an object of one known key');
    }
    const [name = ''] = named;
    const value = (call as Fields)[name];
    switch (name) {
        case 'issues': {
            const { which, since } = fields(value, ['which', 'since']);
            const issues = asked.issues(whichOf(which));
            const at = optional(since);
            if (at === undefined) {
                return issues;
            }
            const moment = Moment.parse(at);
            if (moment === undefined) {
                throw new TypeError('no moment');
            }
            return issues.since(moment);
        }
        case 'pulls':
            return asked.pulls(whichOf(fields(value, ['which'])['which']));
        case 'commits':
            return asked.commits(optional(fields(value, ['reference'])['reference']));
        case 'releases':
            fields(value, []);
            return asked.releases();
        case 'issue':
            return asked.issue(number(value));
        case 'pull':
            return asked.pull(number(value));
        case 'commit':
            return asked.commit(text(value));
        case 'release':
            return asked.release(text(value));
        case 'open_issue': {
            const { title, body, labels, label_ids } = fields(value, [
                'title',
                'body',
                'labels',
                'label_ids',
            ]);
            const issue = new NewIssue(optional(title) ?? '')
                .labels(list(labels).map(text))
                .labelIds(list(label_ids).map(number));
            const text_ = optional(body);
            return asked.openIssue(text_ === undefined ? issue : issue.body(text_));
        }
        case 'open_pull': {
            const { title, head, base, body, draft } = fields(value, [
                'title',
                'head',
                'base',
                'body',
                'draft',
            ]);
            let pull = new NewPull(
                optional(title) ?? '',
                optional(head) ?? '',
                optional(base) ?? '',
            );
            const said = optional(body);
            pull = said === undefined ? pull : pull.body(said);
            return asked.openPull(draft === true ? pull.draft() : pull);
        }
        case 'publish': {
            const {
                tag,
                target,
                name: called,
                body,
                draft,
                prerelease,
            } = fields(value, ['tag', 'target', 'name', 'body', 'draft', 'prerelease']);
            return asked.publish(
                new NewRelease(
                    optional(tag) ?? '',
                    optional(target),
                    optional(called),
                    optional(body),
                    draft === true,
                    prerelease === true,
                ),
            );
        }
        default: {
            const { number: on, body } = fields(value, ['number', 'body']);
            return name === 'comment_on_issue'
                ? asked.commentOnIssue(number(on), text(body))
                : asked.commentOnPull(number(on), text(body));
        }
    }
}

/** Which items a listing names: every one where it names none. */
function whichOf(value: unknown): Which {
    const which = optional(value) ?? 'all';
    if (which !== 'open' && which !== 'all') {
        throw new TypeError('no such which');
    }
    return which;
}

/** What a flow found, as a vector writes it. */
function written(found: unknown): unknown {
    if (found === undefined) {
        return null;
    }
    if (found instanceof Listed) {
        return {
            found: (found as Listed<unknown>).items().map((item) => {
                if (item instanceof Issue || item instanceof PullRequest) {
                    return item.number();
                }
                if (item instanceof Commit) {
                    return item.sha();
                }
                if (item instanceof Release) {
                    return item.tag();
                }
                throw new TypeError('an item no vector writes');
            }),
            whole: found.whole(),
        };
    }
    if (found instanceof Issue) {
        return {
            number: found.number(),
            title: found.title(),
            body: found.body() ?? null,
            state: found.state(),
            author: account(found.author()),
            labels: found.labels(),
            url: found.url(),
            created: time(found.created()),
            updated: time(found.updated()),
            closed: time(found.closed()),
            confidential: found.confidential(),
            reason: found.reason() ?? null,
        };
    }
    if (found instanceof PullRequest) {
        return {
            number: found.number(),
            title: found.title(),
            body: found.body() ?? null,
            state: found.state(),
            draft: found.draft(),
            author: account(found.author()),
            base: found.base() ?? null,
            head: found.head() ?? null,
            head_sha: found.headSha() ?? null,
            merged_by: account(found.mergedBy()),
            labels: found.labels(),
            url: found.url(),
            created: time(found.created()),
            updated: time(found.updated()),
            merged: time(found.merged()),
            closed: time(found.closed()),
        };
    }
    if (found instanceof Commit) {
        return {
            sha: found.sha(),
            message: found.message(),
            author: person(found.author()),
            committer: person(found.committer()),
            login: found.login() ?? null,
            parents: found.parents(),
            url: found.url() ?? null,
        };
    }
    if (found instanceof Release) {
        return {
            tag: found.tag(),
            name: found.name() ?? null,
            body: found.body() ?? null,
            draft: found.draft(),
            prerelease: found.prerelease() ?? null,
            upcoming: found.upcoming() ?? null,
            url: found.url(),
            created: time(found.created()),
            published: time(found.published()),
        };
    }
    if (found instanceof Comment) {
        return {
            id: found.id(),
            body: found.body(),
            author: account(found.author()),
            url: found.url() ?? null,
            created: time(found.created()),
        };
    }
    throw new TypeError('a flow found what no vector writes');
}

function time(at: Moment | undefined): string | null {
    return at === undefined ? null : at.toString();
}

function account(held: Account | undefined): unknown {
    return held === undefined ? null : { login: held.login(), bot: held.bot() };
}

function person(held: Person | undefined): unknown {
    return held === undefined
        ? null
        : { name: held.name(), email: held.email(), at: time(held.at()) };
}
