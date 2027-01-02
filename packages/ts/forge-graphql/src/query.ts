// A query a caller writes, asked of a forge's GraphQL API, and what it answers: its data, kept beside
// the errors it lists, and the rate limit.
//
// A GraphQL API answers what it could of a query and lists what it could not beside it, a field the
// token may not see among them, so an answer with data and errors is an answer: the caller reads
// what came, and the errors say what did not. An answer with no data is refused by what its errors
// say, and the rate limit refuses a query whatever came with it.
//
// GitHub counts a query by the nodes it may answer, not as one request: a query asks for at most
// `MOST_GRAPHQL_FIRST` items of a connection and `MOST_GRAPHQL_NODES` nodes in all, and one that
// asks `GRAPHQL_RATE_LIMIT_FIELD` beside its fields is told what it cost and what is left.

import { isList } from '@nightworksio/lunarlight-shared';
import {
    type Api,
    type Flow,
    type Forge,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    Listing,
    type Moment,
    type Send,
    type Step,
    GRAPHQL_RATE_LIMITED,
} from '@nightworksio/lunarlight-forge';
import {
    checked,
    declined,
    kept,
    limitedInBody,
} from '@nightworksio/lunarlight-forge/family/answer';
import { type SentMembers } from '@nightworksio/lunarlight-forge/family/ask';
import {
    compact,
    connectionIn,
    found,
    graphqlRequest,
    kindOf,
    limited,
    notThere,
} from '@nightworksio/lunarlight-forge/family/graphql';
import { type Graphed, pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import {
    at,
    lastIn,
    listed,
    malformed,
    maybe,
    maybeNumber,
    members,
    number,
    root,
    text,
    textIn,
    wholeIn,
} from '@nightworksio/lunarlight-forge/family/read';
import { run } from '@nightworksio/lunarlight-http';
import {
    type Document,
    type Json,
    type JsonObject,
    Limits,
    type Node,
    parseUnique,
} from '@nightworksio/lunarlight-json';

/**
 * The variables of a query, by their names: each a text, a number, a bool, `null`, or a list or an
 * object of them, written as JSON beside it.
 */
export type Variables = SentMembers;

/** The field a GitHub query asks beside its own to be told its rate limit. */
export const GRAPHQL_RATE_LIMIT_FIELD = 'rateLimit { limit remaining used resetAt cost }';

/** The most items GitHub answers of one connection in one query: it refuses a `first` past it. */
export const MOST_GRAPHQL_FIRST = 100;

/**
 * The most nodes one GitHub query may answer, counted as each connection's `first` times the nodes
 * of the one it is in: GitHub refuses a query that may answer more before it runs it.
 */
export const MOST_GRAPHQL_NODES = 500_000;

/**
 * The `first` a GitHub query asks of a connection for `wanted` items: at least one, as GitHub
 * refuses none, and at most {@link MOST_GRAPHQL_FIRST}.
 *
 * @throws {RangeError} where `wanted` is no whole number of none or more
 */
export function graphqlFirst(wanted: number): number {
    if (!Number.isInteger(wanted) || wanted < 0) {
        throw new RangeError('a number of items is a whole number of none or more');
    }
    return Math.min(Math.max(wanted, 1), MOST_GRAPHQL_FIRST);
}

/**
 * The flow that asks `api`'s GraphQL API `query` with `variables`, a query that changes nothing, so
 * its request may be sent again where it failed in a way that may pass. It is asked at the endpoint
 * `Api.graphqlAt` names, or beside the REST API, with the API's token.
 */
export function graphql(api: Api, query: string, variables: Variables): Querying {
    const asked = graphqlRequest(api, query, variables).with({ repeatable: true });
    return new Querying(api.forge(), asked);
}

/**
 * The flow that asks `api`'s GraphQL API the mutation `query` with `variables`: one that changes
 * what it names, so its request is not sent again on its own.
 */
export function graphqlMutation(api: Api, query: string, variables: Variables): Querying {
    return new Querying(api.forge(), graphqlRequest(api, query, variables));
}

/**
 * The listing of a connection a caller's `query` asks `api` for, at the path `at` of the fields of
 * its data, such as `['repository', 'issues']`, read page by page as the core reads its own: each
 * page asked with `variables`, `$first` the items a page holds, as {@link graphqlFirst} holds it,
 * and `$after` the cursor the page before ended at, `null` on the first. The query declares both
 * and asks the connection for its `nodes` and its `pageInfo { hasNextPage endCursor }`, and may ask
 * its `totalCount`. Each node is listed as it was answered.
 *
 * The listing finds nothing where the first answer names no such connection, as where a field on
 * the path is `null`, or GitHub says the thing it asks of is not there; and is `missing` where a
 * later answer does, so the pages read before it are not taken for all of it.
 *
 * @throws {ForgeError} `bad_name` where `at` is empty or names an empty field, or `variables` is no
 *   object, which `$first` and `$after` are set in
 */
export function connection(
    api: Api,
    query: string,
    variables: Variables,
    at: readonly string[],
): Listing<Json> {
    if (isList(variables) || at.length === 0 || at.includes('')) {
        throw new ForgeError('bad_name');
    }
    const first = graphqlFirst(pageSize(api));
    return Listing.graphed(api, {
        query,
        variables: { ...variables, first, after: null },
        read: (forge, response) => connected(forge, response, at),
        repeatable: true,
    });
}

/**
 * The page of the connection at the path `at` of the data `forge` answered in `response`, or none
 * where the answer names no such connection: a field on the path is not there or `null`, or GitHub
 * says what the query asks of is not there.
 *
 * @throws {ForgeError} as any answer is refused, and as a listing's GraphQL answer is where it lists
 *   other errors; `malformed` where it is no GraphQL answer, an object of a key more than once
 *   among them, or what is at `at` is no connection
 */
function connected(
    forge: Forge,
    response: HttpResponse,
    at: readonly string[],
): Graphed<Json> | undefined {
    const document = unique(checked(forge, response));
    const data = found(forge, response, (node) => node);
    if (data === undefined) {
        return undefined;
    }
    finite(data);
    let node = data;
    let value = (document.value() as JsonObject).member('data');
    for (const field of at) {
        const below = lastIn(node, field);
        if (below === undefined || below.kind === 'null') {
            return undefined;
        }
        node = below;
        value = (value as JsonObject).member(field);
    }
    const page = connectionIn(node, () => undefined);
    if (page.next && page.cursor === undefined) {
        throw malformed();
    }
    const nodes = (value as JsonObject).member('nodes') as readonly Json[];
    return {
        weighed: [],
        after: page.next ? page.cursor : undefined,
        total: page.total,
        items: nodes,
    };
}

/**
 * The flow of a query a caller wrote, as {@link graphql} and {@link graphqlMutation} make it: what
 * the forge answered of it.
 */
export class Querying implements Flow<Answered> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;

    /** @internal */
    constructor(forge: Forge, request: HttpRequest) {
        this.#forge = forge;
        this.#request = request;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} as any answer is refused, and `malformed` where the body is no GraphQL
     *   answer, an object of a key more than once among them; `rate_limited` where an error it
     *   lists is of the type {@link GRAPHQL_RATE_LIMITED}, whatever data came with it, or where it
     *   answers no data and its errors are the rate limit's, with how long until it resets where
     *   the forge said; and `declined` where it answers no data and lists other errors. Each says
     *   the message of every error, joined by `; `
     */
    answer(response: HttpResponse): Step<Answered> {
        return { act: 'done', found: answered(this.#forge, response) };
    }

    /** What the flow finds, its request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Answered> {
        return run(this, send);
    }
}

/** What a forge answered a query: its data, where it answered any, and the errors it listed. */
export class Answered {
    readonly #data: Json | undefined;
    readonly #errors: readonly Unresolved[];
    readonly #rateLimit: RateLimit | undefined;

    /** @internal */
    constructor(
        data: Json | undefined,
        errors: readonly Unresolved[],
        rateLimit: RateLimit | undefined,
    ) {
        this.#data = data;
        this.#errors = errors;
        this.#rateLimit = rateLimit;
    }

    /**
     * The data, as the query asked for it, each number as it is written. It is all of it where no
     * error is listed, and else what the forge could answer: a field it could not is `null`, and an
     * error says why.
     */
    data(): Json | undefined {
        return this.#data;
    }

    /**
     * The errors the forge listed beside the data, each of a part of the query it could not answer,
     * in the order it listed them.
     */
    errors(): readonly Unresolved[] {
        return this.#errors;
    }

    /** The rate limit the query was counted against, where it asked {@link GRAPHQL_RATE_LIMIT_FIELD}. */
    rateLimit(): RateLimit | undefined {
        return this.#rateLimit;
    }
}

/** A step of the path to a field: a field by its name or alias, or an item of a list by its index. */
export type PathPart = string | number;

/**
 * A part of a query the forge could not resolve, as a GraphQL answer lists it among its `errors`:
 * what it says, the kind it names itself by, and the path to the field it is of. It is no error of
 * the call, which answered: the rest of the data stands beside it.
 */
export class Unresolved {
    readonly #message: string | undefined;
    readonly #kind: string | undefined;
    readonly #path: readonly PathPart[];

    /** @internal */
    constructor(message: string | undefined, kind: string | undefined, path: readonly PathPart[]) {
        this.#message = message;
        this.#kind = kind;
        this.#path = path;
    }

    /**
     * What it says, as its text, or as its JSON where it is not one, at most `MOST_SAID`
     * characters of it, with anything that reads as a credential withheld.
     */
    message(): string | undefined {
        return this.#message;
    }

    /**
     * The kind it names itself by: its `type`, as GitHub writes one, such as `NOT_FOUND`, or else the
     * `code` of its `extensions`, as GraphQL's convention has a server write one.
     */
    kind(): string | undefined {
        return this.#kind;
    }

    /**
     * The path to the field it is of, from the query's own: empty where it is of the query as a
     * whole. An index is at most 2^53 − 1, as no list is longer.
     */
    path(): readonly PathPart[] {
        return this.#path;
    }
}

/**
 * GitHub's GraphQL rate limit, as a query that asks {@link GRAPHQL_RATE_LIMIT_FIELD} is told it: the
 * points an hour allows, those left, those used, when they are given back, and what the query cost.
 */
export class RateLimit {
    readonly #limit: number;
    readonly #remaining: number;
    readonly #used: number | undefined;
    readonly #reset: Moment;
    readonly #cost: number | undefined;

    /** @internal */
    constructor(
        limit: number,
        remaining: number,
        used: number | undefined,
        reset: Moment,
        cost: number | undefined,
    ) {
        this.#limit = limit;
        this.#remaining = remaining;
        this.#used = used;
        this.#reset = reset;
        this.#cost = cost;
    }

    /** The points the hour allows. */
    limit(): number {
        return this.#limit;
    }

    /** The points left until {@link RateLimit.reset}. */
    remaining(): number {
        return this.#remaining;
    }

    /** The points used this hour, where the query asked. */
    used(): number | undefined {
        return this.#used;
    }

    /** When every point is given back. */
    reset(): Moment {
        return this.#reset;
    }

    /** The points the query cost, where it asked. */
    cost(): number | undefined {
        return this.#cost;
    }
}

/** The arrays and objects open at once that the Rust crate's reader takes: it refuses the 128th. */
const MOST_DEPTH = 127;

/**
 * What `forge` answered a query in `response`, as {@link Querying} reads it.
 *
 * @internal
 */
export function answered(forge: Forge, response: HttpResponse): Answered {
    const document = unique(checked(forge, response));
    const envelope = members(document.root());
    const given = envelope.get('data');
    const data = given === undefined || given.kind === 'null' ? undefined : given;
    const listedErrors = listed(envelope, 'errors');
    for (const node of [data, ...listedErrors]) {
        if (node !== undefined) {
            finite(node);
        }
    }
    const errors = listedErrors.map(unresolvedIn);
    const said = saidBy(errors);
    if (errors.some((error) => error.kind() === GRAPHQL_RATE_LIMITED)) {
        throw limitedInBody(response, said);
    }
    if (data !== undefined) {
        const value = (document.value() as JsonObject).member('data');
        return new Answered(value, errors, rateLimitIn(data));
    }
    if (errors.length === 0) {
        throw malformed();
    }
    if (limited(forge, response, listedErrors)) {
        throw limitedInBody(response, said);
    }
    throw declined(response.status, said);
}

/**
 * What `errors` say, each message joined to the next by `; `.
 *
 * @internal
 */
export function saidBy(errors: readonly Unresolved[]): string {
    return errors.flatMap((error) => error.message() ?? []).join('; ');
}

/**
 * What `forge` answered in `response` a query of `count` things, the first under the alias `m0`, the
 * next under `m1`: each as the JSON at its alias, `null` where it is not there, or the first error
 * the forge lists of it or of a field below it, whatever it answered at the alias beside that, as it
 * is a part of the thing and no more. One the token may not see leaves the others read.
 *
 * @internal
 * @throws {ForgeError} as any answer is refused; `malformed` where the body is not a GraphQL answer,
 *   or leaves an alias out; `rate_limited` where its errors are the rate limit's, as `limited` tells,
 *   which refuses the query whole; and `declined` where an error is of none of the aliases, or no
 *   data came, which is no answer of any of them
 */
export function aliased(
    forge: Forge,
    response: HttpResponse,
    count: number,
): readonly (Node | Unresolved)[] {
    const envelope = members(root(checked(forge, response)));
    const data = maybe(envelope, 'data');
    const written = listed(envelope, 'errors');
    for (const node of [data, ...written]) {
        if (node !== undefined) {
            finite(node);
        }
    }
    const errors = written.map((node) => ({ said: unresolvedIn(node), gone: notThere(node) }));
    const names = Array.from({ length: count }, (_, index) => `m${String(index)}`);
    const refused = new Map<PathPart | undefined, Unresolved>();
    if (!errors.every((error) => error.gone)) {
        const said = saidBy(errors.map((error) => error.said));
        if (limited(forge, response, written)) {
            throw limitedInBody(response, said);
        }
        const asked = new Set<PathPart | undefined>(names);
        if (data === undefined || !errors.every((error) => asked.has(error.said.path()[0]))) {
            throw declined(response.status, said);
        }
        // From the last, so that the first error of a thing is the one kept.
        for (const error of errors.filter((one) => !one.gone).reverse()) {
            refused.set(error.said.path()[0], error.said);
        }
    }
    if (data === undefined) {
        throw malformed();
    }
    const answers = members(data);
    return names.map((name) => {
        const answer = refused.get(name) ?? answers.get(name);
        if (answer === undefined) {
            throw malformed();
        }
        return answer;
    });
}

/** `body` read whole, refused as `malformed` where it is no JSON or an object has a key twice. */
export function unique(body: string): Document {
    try {
        return parseUnique(body, new Limits().bytes(Number.MAX_SAFE_INTEGER).depth(MOST_DEPTH));
    } catch {
        // A `JsonError`, which is all `parseUnique` throws.
        throw malformed();
    }
}

/**
 * That each number `node` holds is one a double holds, as the Rust crate reads one whose kind it
 * does not know: it refuses a number too large for a double.
 */
function finite(node: Node): void {
    if (node.kind === 'number' && !Number.isFinite(Number(node.said))) {
        throw malformed();
    }
    for (const child of node.children) {
        finite(child);
    }
}

/** `node`, an object as a GraphQL answer lists an error, read. */
function unresolvedIn(node: Node): Unresolved {
    const found = members(node);
    const message = found.get('message');
    let said: string | undefined;
    if (message !== undefined && message.kind !== 'null') {
        said = kept(message.kind === 'string' ? text(found, 'message') : compact(message));
    }
    const path = found.get('path');
    const steps = path === undefined || path.kind === 'null' ? [] : listed(found, 'path');
    return new Unresolved(said, kindOf(node), steps.map(step));
}

/** A step of an error's path: a name, or an index of no more than 2^53 − 1. */
function step(node: Node): PathPart {
    return node.kind === 'string' ? textIn(node) : wholeIn(node);
}

/**
 * The rate limit `data` names at its root, where it names one.
 *
 * @throws {ForgeError} `malformed` where it names one that is not GitHub's `rateLimit`
 */
function rateLimitIn(data: Node): RateLimit | undefined {
    if (data.kind !== 'object') {
        return undefined;
    }
    const node = members(data).get('rateLimit');
    if (node === undefined || node.kind === 'null') {
        return undefined;
    }
    const found = members(node);
    return new RateLimit(
        number(found, 'limit'),
        number(found, 'remaining'),
        maybeNumber(found, 'used'),
        at(text(found, 'resetAt')),
        maybeNumber(found, 'cost'),
    );
}
