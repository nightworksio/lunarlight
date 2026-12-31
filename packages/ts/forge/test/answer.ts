// What this package answers for a vector of `vectors/forge/`, whose shapes are written at the head
// of `crates/lunarlight-forge/tests/vectors.rs`. What a case does is named by its first directory,
// which `cases.ts` hands over as `kind`.

import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';
import { PrivateKey, type Sign } from '@nightworksio/lunarlight-crypto';
import { type HttpRequest, exposedBody, headerIn } from '@nightworksio/lunarlight-http';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

import { driven } from '../../tools/flows.ts';
import {
    type Answer,
    type Fields,
    type Places,
    fields,
    headerPlaces,
    list,
    mostBytesPlaces,
    number,
    optional,
    text,
} from '../../tools/vectors.ts';
import {
    Api,
    Author,
    App,
    Branch,
    Change,
    Check,
    Comment,
    Commit,
    Committed,
    Cursor,
    Entry,
    File,
    type Flow,
    ForgeError,
    type HttpResponse,
    Installation,
    InstallationToken,
    type Installed,
    Issue,
    type Judged,
    Kept,
    Limits,
    Listed,
    Listing,
    Moment,
    Narrowing,
    NewIssue,
    NewPull,
    PullEdit,
    NewRelease,
    On,
    type Polled,
    PullRequest,
    Release,
    type Repository,
    Required,
    type Sought,
    Revision,
    Token,
    Validators,
    forgeNamed,
} from '../src/index.ts';
import { account, enterprise, person, time, whichOf } from './item.ts';
import { type Calls, type Known, writtenBy } from './calls.ts';
import { core, host, within } from './extra/core.ts';
import { REST_CALLS, restFlow, restWritten } from './rest.ts';

/**
 * The places a refusal names beside its kind: http's, of a header; the most bytes of an answer too
 * long that were read, where the limit is named; the file a conflict names; and what the forge
 * said, where it said why.
 */
export const places: Places = (error) => {
    if (error instanceof Detailed) {
        return { ...places(error.refused), detail: error.refused.detail ?? NO_MEMBER };
    }
    const { path, said } = error as { readonly path?: string; readonly said?: string };
    return {
        ...headerPlaces(error),
        ...mostBytesPlaces(error),
        ...(path === undefined ? {} : { path }),
        ...(said === undefined ? {} : { said }),
    };
};

/** What a case writes where no one member of an answer is what did not read. */
const NO_MEMBER = 'none';

/** A refusal of a case that names the member an answer did not read for, which it is held to. */
class Detailed extends Error {
    readonly kind: string;
    readonly refused: ForgeError;

    constructor(refused: ForgeError) {
        super(refused.message);
        this.kind = refused.kind;
        this.refused = refused;
    }
}

/** What this package answers for `input`, by what it does. */
export const answer: Answer = answerWith();

/**
 * What a package answers for `input`, by what it does, with the calls of `families` beside those of
 * the core: a family's package answers its vectors so, through the core's runner.
 */
export function answerWith(...families: readonly Calls[]): Answer {
    const known: Known = [...families, core];
    return ({ detailed, ...input }) => {
        try {
            return answerOf(input, known);
        } catch (error) {
            throw detailed === true && error instanceof ForgeError ? new Detailed(error) : error;
        }
    };
}

/** What is answered for `input`, by what it does, with the calls `known` beside this file's. */
function answerOf(input: Fields, known: Known): unknown {
    const read = fields(input, INPUTS);
    const kind = text(read['kind']);
    for (const one of known) {
        const answered = one.kinds?.[kind];
        if (answered !== undefined) {
            return answered(read);
        }
    }
    switch (kind) {
        case 'repository':
            return { url: repository(read, 'path').url() };
        case 'request':
            return request(read, known);
        case 'answer':
            return answered(read, known);
        case 'pages':
            return pages(read, known);
        case 'poll':
            return polled(read, known);
        case 'until':
            return until(read, known);
        case 'flow':
            return flowed(read, known);
        case 'host':
            return host(read);
        case 'app/jwt':
            return jwt(read);
        case 'app/request':
            return request(read, known);
        case 'app/flow':
            return flowed(read, known);
        default:
            throw new TypeError(`no kind of case ${kind}`);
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
    'stop_outside',
    'call',
    'status',
    'headers',
    'body',
    'most_bytes',
    'answers',
    'cursor',
    'most_pages',
    'every',
    'rule',
    'bytes',
    'commits',
    'github_pushed',
    'issuer',
    'at',
    'lasts',
    'key',
    'host',
    'headed',
    'root',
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
    'last_commit',
    'release',
    'open_issue',
    'open_pull',
    'edit_pull',
    'close_pull',
    'publish',
    'comment_on_issue',
    'comment_on_pull',
    'file',
    'commit_files',
    'commit_files_from',
    'branch',
    'create_branch',
    'delete_branch',
    'move_branch',
    'move_branch_from',
    'tree',
    'checks',
    'required_checks',
    'keep_comment',
    'installation',
    'installation_token',
    'revoke_installation_token',
    ...REST_CALLS,
];

/** The calls the core answers: this file's, and the core's in `extra/core.ts`. */
export const CORE_CALLS: readonly string[] = [...CALLS, ...core.calls];

/**
 * RS256 as WebCrypto makes it, which every host the vectors run in has: the one algorithm an app's
 * JWT is signed under, with the private key the vector names.
 */
const sign: Sign = async (_, key, message) => {
    const pkcs8 = (key as PrivateKey).exposePkcs8();
    const rs256 = { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' };
    const imported = await crypto.subtle.importKey('pkcs8', pkcs8, rs256, false, ['sign']);
    return new Uint8Array(await crypto.subtle.sign(rs256, imported, message));
};

/** An app's JWT, as `app/jwt/…` writes it. */
async function jwt(input: Fields): Promise<unknown> {
    let app = App.of(text(input['issuer']));
    if (input['lasts'] !== undefined) {
        app = app.lasting(number(input['lasts']));
    }
    const moment = Moment.parse(text(input['at']));
    const der = fromBase64(text(fields(input['key'], ['pkcs1'])['pkcs1']));
    if (moment === undefined || der === undefined) {
        throw new TypeError('no moment, or no key');
    }
    const key = PrivateKey.fromPkcs1(SecretBytes.of(der));
    const signingInput = app.signingInput(moment);
    const signed = await app.sign(sign, key, moment);
    return { signing_input: signingInput, jwt: signed.expose() };
}

/** An installation token the flow found, with what it was asked to be narrowed to. */
class Narrowed {
    readonly token: InstallationToken;
    readonly narrowing: Narrowing;

    constructor(token: InstallationToken, narrowing: Narrowing) {
        this.token = token;
        this.narrowing = narrowing;
    }
}

/** The flow that asks for an installation token, which finds it with what it was narrowed to. */
function minting(asked: Repository, value: unknown): Flow<unknown> {
    const { installation, repositories, repository_ids, permissions } = fields(value, [
        'installation',
        'repositories',
        'repository_ids',
        'permissions',
    ]);
    let narrowing = new Narrowing();
    for (const name of list(repositories)) {
        narrowing = narrowing.repository(text(name));
    }
    for (const id of list(repository_ids)) {
        narrowing = narrowing.repositoryId(number(id));
    }
    for (const pair of list(permissions)) {
        const [name, level] = list(pair).map(text);
        narrowing = narrowing.permission(name ?? '', level ?? '');
    }
    const flow = asked.api().installationToken(number(installation), narrowing);
    return {
        start: () => flow.start(),
        answer: (response) => {
            const step = flow.answer(response);
            return step.act === 'done'
                ? { act: 'done', found: new Narrowed(step.found, narrowing) }
                : step;
        },
    };
}

/** Where the installation `value` names is looked up. */
function installed(value: unknown): Installed {
    const { id, repository, organization, user, owner } = fields(value, [
        'id',
        'repository',
        'organization',
        'user',
        'owner',
    ]);
    if (id !== undefined) {
        return { id: number(id) };
    }
    if (repository !== undefined) {
        return { repository: text(repository) };
    }
    if (organization !== undefined) {
        return { organization: text(organization) };
    }
    return user === undefined ? { owner: text(owner) } : { user: text(user) };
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
    if (input['stop_outside'] === true) {
        limits = limits.stopOutside();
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
function request(input: Fields, known: Known): unknown {
    const asked = flow(repository(input, 'repository'), input['call'], known).start();
    return {
        ...writtenRequest(asked),
        headers: asked.headers.map(([name, value]) => `${name}: ${value.expose()}`),
    };
}

/** `asked`'s method, URL and body, as a vector writes them. */
function writtenRequest(asked: HttpRequest): {
    readonly method: string;
    readonly url: string;
    readonly body: unknown;
} {
    const body = exposedBody(asked);
    return {
        method: asked.method,
        url: asked.url.expose(),
        body:
            body === undefined
                ? null
                : (JSON.parse(
                      typeof body === 'string' ? body : new TextDecoder().decode(body),
                  ) as unknown),
    };
}

/** The headers `value` holds, each a pair of texts. */
export function headersOf(value: unknown): (readonly [string, string])[] {
    return list(value).map((pair) => {
        const [name, held] = list(pair).map(text);
        return [name ?? '', held ?? ''] as const;
    });
}

/**
 * What the call finds in the answers the input holds, and each request it asked for: with its
 * headers, each `[name, value]`, where `headed` holds its place, as `cases.ts` reads them from what
 * the case expects.
 */
function flowed(input: Fields, known: Known): unknown {
    const asked = repository(input, 'repository');
    const responses = list(input['answers']).map((page): HttpResponse => {
        const { status, headers, body, most_bytes } = fields(page, [
            'status',
            'headers',
            'body',
            'most_bytes',
        ]);
        return within(number(status), headersOf(headers), body, most_bytes);
    });
    const { found, requests } = writtenOver(flow(asked, input['call'], known), responses, known);
    const headed = list(input['headed'] ?? []);
    return {
        found,
        asked: requests.map((request, at) =>
            headed.includes(at)
                ? {
                      ...writtenRequest(request),
                      headers: request.headers.map(([name, value]) => [name, value.expose()]),
                  }
                : writtenRequest(request),
        ),
    };
}

/** What the call finds in the one answer the input holds. */
function answered(input: Fields, known: Known): unknown {
    const asked = repository(input, 'repository');
    const response = within(
        number(input['status']),
        headersOf(input['headers']),
        input['body'],
        input['most_bytes'],
    );
    return writtenOver(flow(asked, input['call'], known), [response], known).found;
}

/** The answers to a listing's pages the input holds, each with its `Link` where it names one. */
function pagesOf(input: Fields): HttpResponse[] {
    return list(input['answers']).map((page): HttpResponse => {
        const { status, link, headers, body } = fields(page, ['status', 'link', 'headers', 'body']);
        const named = optional(link);
        return {
            status: number(status),
            headers: [
                ...headersOf(headers),
                ...(named === undefined ? [] : [['Link', named] as const]),
            ],
            body: text(body),
        };
    });
}

/** What a listing finds in the pages the input holds, and the URL of each page it asked for. */
function pages(input: Fields, known: Known): unknown {
    const asked = repository(input, 'repository');
    const responses = pagesOf(input);
    const { found, requests } = writtenOver(flow(asked, input['call'], known), responses, known);
    const listing = (found ?? { found: null, whole: null }) as Fields;
    return {
        found: listing['found'] ?? null,
        whole: listing['whole'] ?? null,
        asked: requests.map((request) => request.url.expose()),
    };
}

/** A text that may be `null`, or nothing. */
function nullable(value: unknown): string | undefined {
    return value === null ? undefined : optional(value);
}

/** The cursor `value` writes: `{ etag, last_modified, mark, seen }`, its mark an RFC 3339 time. */
function cursorOf(value: unknown): Cursor {
    const { etag, last_modified, mark, seen } = fields(value, [
        'etag',
        'last_modified',
        'mark',
        'seen',
    ]);
    const at = nullable(mark);
    return new Cursor(
        new Validators(nullable(etag), nullable(last_modified)),
        at === undefined ? undefined : Moment.parse(at)?.epochNanoseconds,
        list(seen).map(text),
    );
}

/** What a poll of a listing finds in the pages the input holds, and what it asked. */
function polled(input: Fields, known: Known): unknown {
    const asked = repository(input, 'repository');
    const listing = flow(asked, input['call'], known);
    if (!(listing instanceof Listing)) {
        throw new TypeError('a poll reads back a listing');
    }
    const reading = (listing as Listing<unknown>).readBack(
        cursorOf(input['cursor']),
        number(input['most_pages']),
    );
    // Where it hands back every item, each is written as `[item, fresh]`.
    const every = input['every'] === true;
    const poll: Flow<Polled<unknown> | undefined> = every ? reading.every() : reading;
    const keyed = (items: readonly unknown[]): unknown[] => {
        if (!every) {
            return (written(new Listed(items, true), known) as Fields)['found'] as unknown[];
        }
        const judged = items as readonly Judged<unknown>[];
        const keys = (
            written(
                new Listed(
                    judged.map((one) => one.item),
                    true,
                ),
                known,
            ) as Fields
        )['found'] as unknown[];
        return keys.map((key, at) => [key, judged[at]?.fresh]);
    };
    const responses = pagesOf(input);
    const { found, requests } = came(poll, responses);
    const [first] = requests;
    const conditional = ['If-None-Match', 'If-Modified-Since'].flatMap((name) => {
        const value = first === undefined ? undefined : headerIn(first, name);
        return value === undefined ? [] : [[name, value.expose()]];
    });
    const cursor = found?.cursor();
    return {
        found: found === undefined ? null : keyed(found.items()),
        cut: found?.cut() ?? null,
        changed: found?.changed() ?? null,
        cursor:
            cursor === undefined
                ? null
                : {
                      etag: cursor.validators.etag ?? null,
                      last_modified: cursor.validators.lastModified ?? null,
                      mark: cursor.mark === undefined ? null : String(cursor.mark),
                      seen: cursor.seen,
                  },
        asked: requests.map((request) => request.url.expose()),
        conditional,
    };
}

/** What a read of a listing until a rule stops it finds in the pages the input holds. */
function until(input: Fields, known: Known): unknown {
    const asked = repository(input, 'repository');
    const listing = flow(asked, input['call'], known);
    if (!(listing instanceof Listing)) {
        throw new TypeError('a rule reads a listing');
    }
    // The rule answers each page as the case says, and `on` past what it says.
    const rule = list(input['rule'] ?? []).map((said) => {
        if (said !== 'on' && said !== 'stop') {
            throw new TypeError('a rule answers on or stop');
        }
        return said;
    });
    const handed: number[] = [];
    const reading = (listing as Listing<unknown>).until(number(input['most_pages']), (items) => {
        handed.push(items.length);
        return rule[handed.length - 1] ?? 'on';
    });
    const { found, requests } = came<Sought<unknown> | undefined>(reading, pagesOf(input));
    const keyed =
        found === undefined
            ? null
            : (written(new Listed(found.items(), true), known) as Fields)['found'];
    return {
        found: keyed,
        handed,
        whole: found?.whole() ?? null,
        stopped: found?.stopped() ?? null,
        cut: found?.cut() ?? null,
        asked: requests.map((request) => request.url.expose()),
    };
}

/**
 * What `flow` found over `answers`, each request it asked for, and what it found; what it threw is
 * thrown, as the case reads it.
 */
function came<T>(
    asking: Flow<T>,
    answers: readonly HttpResponse[],
): { readonly found: T; readonly requests: HttpRequest[] } {
    const ran = driven(asking, answers[Symbol.iterator]());
    if (ran.came === undefined) {
        throw new Error('the flow asked for more than was answered');
    }
    if ('failed' in ran.came) {
        throw ran.came.failed;
    }
    return { found: ran.came.found, requests: ran.sent };
}

/** What `flow` makes of `answers`, written as a vector writes it, and each request it asked for. */
function writtenOver(
    asking: Flow<unknown>,
    answers: readonly HttpResponse[],
    known: Known,
): { readonly found: unknown; readonly requests: HttpRequest[] } {
    const { found, requests } = came(asking, answers);
    return { found: written(found, known), requests };
}

/** The flow the call names, one of this file's or of the calls `known`. */
function flow(asked: Repository, call: unknown, known: Known): Flow<unknown> {
    const names = [...CALLS, ...known.flatMap((one) => one.calls)];
    const named = names.filter((name) => name in fields(call, names));
    if (named.length !== 1) {
        throw new TypeError('a call is an object of one known key');
    }
    const [name = ''] = named;
    const value = (call as Fields)[name];
    const theirs = known.find((one) => one.calls.includes(name));
    if (theirs !== undefined) {
        return theirs.flow(asked, name, value);
    }
    switch (name) {
        case 'issues': {
            const { which, since, without_confidential } = fields(value, [
                'which',
                'since',
                'without_confidential',
            ]);
            const listed = asked.issues(whichOf(which));
            const issues = without_confidential === true ? listed.withoutConfidential() : listed;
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
        case 'last_commit': {
            const { reference, path } = fields(value, ['reference', 'path']);
            return asked.lastCommit(text(reference), text(path));
        }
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
        case 'edit_pull': {
            const {
                number: on,
                title,
                body,
                base,
            } = fields(value, ['number', 'title', 'body', 'base']);
            return asked.editPull(
                number(on),
                new PullEdit(optional(title), optional(body), optional(base)),
            );
        }
        case 'close_pull':
            return asked.closePull(number(value));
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
        case 'comment_on_issue':
        case 'comment_on_pull': {
            const { number: on, body } = fields(value, ['number', 'body']);
            return name === 'comment_on_issue'
                ? asked.commentOnIssue(number(on), text(body))
                : asked.commentOnPull(number(on), text(body));
        }
        case 'file': {
            const { branch, path } = fields(value, ['branch', 'path']);
            return asked.file(text(branch), text(path));
        }
        case 'commit_files':
            return asked.commitFiles(...changing(value));
        case 'commit_files_from': {
            const { head, change } = fields(value, ['head', 'change']);
            return asked.commitFilesFrom(...changing(change), text(head));
        }
        case 'branch':
            return asked.branch(text(value));
        case 'create_branch': {
            const { name: called, from } = fields(value, ['name', 'from']);
            return asked.createBranch(text(called), text(from));
        }
        case 'delete_branch':
            return asked.deleteBranch(text(value));
        case 'move_branch_from': {
            const { name: called, from, to } = fields(value, ['name', 'from', 'to']);
            return asked.moveBranchFrom(text(called), text(from), text(to));
        }
        case 'move_branch': {
            const { name: called, to, force } = fields(value, ['name', 'to', 'force']);
            return asked.moveBranch(text(called), text(to), force === true);
        }
        case 'tree': {
            const { reference, path } = fields(value, ['reference', 'path']);
            return asked.tree(text(reference), optional(path));
        }
        case 'checks':
            return asked.checks(text(value));
        case 'required_checks':
            return asked.requiredChecks(text(value));
        case 'installation':
            return asked.api().installation(installed(value));
        case 'installation_token':
            return minting(asked, value);
        case 'revoke_installation_token':
            fields(value, []);
            return asked.api().revokeInstallationToken();
        case 'keep_comment':
            return keepComment(asked, value);
        default:
            return restFlow(asked, name, value);
    }
}

/** The flow that keeps the comment `value` names up to date. */
function keepComment(asked: Repository, value: unknown): Flow<unknown> {
    const { issue, pull, marker, body, by } = fields(value, [
        'issue',
        'pull',
        'marker',
        'body',
        'by',
    ]);
    let on: On;
    if (issue !== undefined && pull === undefined) {
        on = On.issue(number(issue));
    } else if (issue === undefined && pull !== undefined) {
        on = On.pull(number(pull));
    } else {
        throw new TypeError('a comment is kept on an issue or a pull request');
    }
    return asked.keepComment(on, text(by), text(marker), text(body));
}

/** The branch `value` names, and the change it names. */
export function changing(value: unknown): [string, Change] {
    const { branch, message, files, author, committer } = fields(value, [
        'branch',
        'message',
        'files',
        'author',
        'committer',
    ]);
    let change = Change.new(text(message));
    if (author !== undefined) {
        change = change.by(authorOf(author));
    }
    if (committer !== undefined) {
        change = change.committedBy(authorOf(committer));
    }
    for (const file of list(files)) {
        const held = fields(file, ['create', 'update', 'delete', 'content', 'base64', 'revision']);
        const written = optional(held['base64']);
        const bytes =
            optional(held['content']) ??
            (written === undefined ? new Uint8Array() : fromBase64(written));
        if (bytes === undefined) {
            throw new TypeError('a file holds no base64');
        }
        const revision = new Revision(optional(held['revision']) ?? '');
        const [create, update, remove] = [held['create'], held['update'], held['delete']].map(
            optional,
        );
        if (create !== undefined && update === undefined && remove === undefined) {
            change = change.create(create, bytes);
        } else if (create === undefined && update !== undefined && remove === undefined) {
            change = change.update(update, bytes, revision);
        } else if (create === undefined && update === undefined && remove !== undefined) {
            change = change.delete(remove, revision);
        } else {
            throw new TypeError('a file is created, updated or deleted');
        }
    }
    return [text(branch), change];
}

/** A person a commit names, as a vector writes one. */
export function authorOf(value: unknown): Author {
    const { name, email } = fields(value, ['name', 'email']);
    return Author.new(text(name), text(email));
}

/** What a flow found, as a vector writes it, an item of the calls `known` as they write it. */
export function written(found: unknown, known: Known = []): unknown {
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
                if (item instanceof Entry) {
                    return { path: item.path(), sha: item.sha(), kind: item.kind() };
                }
                if (item instanceof Check) {
                    return {
                        name: item.name(),
                        kind: item.kind(),
                        state: item.state(),
                        said: item.said(),
                        url: item.url() ?? null,
                        description: item.description() ?? null,
                        allowed_to_fail: item.allowedToFail(),
                    };
                }
                const rest = restWritten(item) ?? writtenBy(known, item);
                if (rest !== undefined) {
                    return rest;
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
    if (found instanceof Required) {
        return { checks: found.checks(), pipeline: found.pipeline() };
    }
    if (found instanceof Kept) {
        return { kept: found.name(), comment: written(found.item(), known) };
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
    if (found instanceof File) {
        return {
            path: found.path(),
            sha: found.sha(),
            revision: found.revision().asStr(),
            base64: base64(found.content()),
        };
    }
    if (found instanceof Committed) {
        return { commit: found.commit() };
    }
    if (found instanceof Branch) {
        return { name: found.name(), sha: found.sha(), protected: found.protected() };
    }
    if (found instanceof Installation) {
        return {
            id: found.id(),
            app: found.app() ?? null,
            slug: found.slug() ?? null,
            client_id: found.clientId() ?? null,
            account: account(found.account()),
            enterprise: enterprise(found.enterprise()),
            target: found.target() ?? null,
            selection: found.selection() ?? null,
            permissions: Object.fromEntries(found.permissions()),
            suspended: time(found.suspended()),
        };
    }
    if (found instanceof Narrowed) {
        const { token, narrowing } = found;
        return {
            token: token.token().expose(),
            expires: token.expires().toString(),
            permissions: Object.fromEntries(token.permissions()),
            selection: token.selection() ?? null,
            repositories:
                token.repositories()?.map((one) => ({
                    id: one.id(),
                    name: one.name(),
                    full_name: one.fullName(),
                })) ?? null,
            within: token.within(narrowing),
        };
    }
    const rest = restWritten(found) ?? writtenBy(known, found);
    if (rest === undefined) {
        throw new TypeError('a flow found what no vector writes');
    }
    return rest;
}
