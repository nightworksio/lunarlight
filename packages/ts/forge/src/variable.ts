// A repository's CI variables: GitHub's Actions variables, GitLab's project variables and
// Forgejo's Actions variables, listed, read, written and removed.

import { utf8 } from '@nightworksio/lunarlight-bytes';
import type { HttpRequest, HttpResponse, Step } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';
import { Secret, inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Page } from './account.ts';
import { saidIn, written } from './answer.ts';
import { type Members, bodyOf } from './body.ts';
import { Acting, Get } from './flow.ts';
import { type Forge, sizedBy } from './forge.ts';
import { type End, Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { ForgeError } from './error.ts';
import { segment } from './names.ts';
import { atAny, items, maybeNumber, maybeText, members, needed, root, text } from './read.ts';
import type { Repository } from './repository.ts';

/** How many variables GitHub lists on a page at most, whatever a page asks for. */
export const GITHUB_VARIABLES_PAGE = 30;

/**
 * What GitLab says of a variable whose key is there, beside a `400`, as its API documents for
 * making a variable: `<key> has already been taken`.
 */
const TAKEN = 'has already been taken';

/**
 * The flow that makes something that must not be there yet, a variable, and reads only whether the
 * forge did: refused as `conflict` where it is there, which GitHub and Forgejo answer with `409`
 * and GitLab with a `400` that says its key is taken; and as an `Acting` is otherwise.
 *
 * Its request is not said to be repeatable: sent again after it was made, it is refused.
 */
export class Making extends Acting {
    readonly #forge: Forge;

    /**
     * The flow that sends `request`, which makes what must not be there yet.
     *
     * @internal
     */
    constructor(forge: Forge, request: HttpRequest) {
        super(forge, request);
        this.#forge = forge;
    }

    /**
     * @throws {ForgeError} `conflict` where it is there, and as `Acting` throws otherwise
     */
    override answer(response: HttpResponse): Step<undefined> {
        // What is written refuses GitLab's `400` alone as a conflict, whatever else says it.
        const taken = this.#forge === 'gitlab' && (saidIn(response)?.includes(TAKEN) ?? false);
        if (response.status === 409 || taken) {
            written(this.#forge, response);
        }
        return super.answer(response);
    }
}

/**
 * A CI variable: a name and the text a job reads under it.
 *
 * A variable is not a secret, as each forge keeps its secrets apart, but what a job is handed may
 * be anything, so its JSON and what Node's inspector prints show its value by its length alone, as
 * a file's content is shown, and a write sends it as a `Secret` body.
 */
export class Variable {
    readonly #name: string;
    readonly #value: string | undefined;
    readonly #created: Moment | undefined;
    readonly #updated: Moment | undefined;

    private constructor(
        name: string,
        value: string | undefined,
        created: Moment | undefined,
        updated: Moment | undefined,
    ) {
        this.#name = name;
        this.#value = value;
        this.#created = created;
        this.#updated = updated;
    }

    /**
     * The variable `node` describes, as `forge` writes one: GitHub's `name` and `value`, GitLab's
     * `key` and `value`, Forgejo's `name` and `data`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Variable {
        if (forge === 'github') {
            const found = members(node);
            const read = {
                name: text(found, 'name'),
                value: maybeText(found, 'value'),
                created: maybeText(found, 'created_at'),
                updated: maybeText(found, 'updated_at'),
            };
            return new Variable(read.name, read.value, atAny(read.created), atAny(read.updated));
        }
        const [name, value] = forge === 'gitlab' ? ['key', 'value'] : ['name', 'data'];
        const found = members(node);
        return new Variable(text(found, name), maybeText(found, value), undefined, undefined);
    }

    /** Its name, as the forge writes it: GitHub and Forgejo in upper case. */
    name(): string {
        return this.#name;
    }

    /** Its value, where the forge shows it: GitLab shows none of a variable it hides. */
    value(): string | undefined {
        return this.#value;
    }

    /** When it was made, on GitHub, which alone says. */
    created(): Moment | undefined {
        return this.#created;
    }

    /** When it last changed, on GitHub, which alone says. */
    updated(): Moment | undefined {
        return this.#updated;
    }

    /** Its name and when it changed, and its value by its length alone. */
    toJSON(): {
        readonly name: string;
        readonly value: string | null;
        readonly created: Moment | null;
        readonly updated: Moment | null;
    } {
        return {
            name: this.#name,
            value: this.#value === undefined ? null : `${String(utf8(this.#value).length)} bytes`,
            created: this.#created ?? null,
            updated: this.#updated ?? null,
        };
    }
}

inspectedAs(Variable, 'Variable', (one) => one.toJSON());

/**
 * The variables one page of `forge`'s lists, and how many: GitHub's as its `variables`, with how
 * many it lists in all where the page says, its `total_count`. GitLab says it in its `X-Total`,
 * which the listing reads.
 */
function page(
    forge: Forge,
    body: string,
): Page<Variable> | readonly [readonly Variable[], number, End, number] {
    const node = root(body);
    if (forge !== 'github') {
        const listed = items(node);
        return [listed.map((one) => Variable.read(forge, one)), listed.length];
    }
    const found = members(node);
    const listed = items(needed(found, 'variables'));
    const read = listed.map((one) => Variable.read(forge, one));
    const total = maybeNumber(found, 'total_count');
    return total === undefined ? [read, listed.length] : [read, listed.length, 'paged', total];
}

/** The variable `forge` answered with. */
function one(forge: Forge, body: string): Variable {
    return Variable.read(forge, root(body));
}

/**
 * How GitLab keeps a variable: whether it masks its value in a job's log, whether it reads it as it
 * is rather than expanding the `$` in it, and whether it hands it only to the jobs of protected
 * branches and tags. GitHub and Forgejo keep each variable alike, and take none of these.
 */
export class VariableOptions {
    readonly #masked: boolean;
    readonly #raw: boolean;
    readonly #protected: boolean;

    /** None of them: a variable GitLab shows, expands and hands to every job, as it keeps one. */
    constructor(masked = false, raw = false, isProtected = false) {
        this.#masked = masked;
        this.#raw = raw;
        this.#protected = isProtected;
    }

    /** The same, its value masked in a job's log. */
    masked(): VariableOptions {
        return new VariableOptions(true, this.#raw, this.#protected);
    }

    /** The same, its value read as it is, a `$` in it not expanded. */
    raw(): VariableOptions {
        return new VariableOptions(this.#masked, true, this.#protected);
    }

    /** The same, handed only to the jobs of protected branches and tags. */
    protected(): VariableOptions {
        return new VariableOptions(this.#masked, this.#raw, true);
    }

    /** Whether its value is masked in a job's log. */
    isMasked(): boolean {
        return this.#masked;
    }

    /** Whether its value is read as it is. */
    isRaw(): boolean {
        return this.#raw;
    }

    /** Whether it is handed only to the jobs of protected branches and tags. */
    isProtected(): boolean {
        return this.#protected;
    }

    /**
     * `body`, a GitLab variable's, with these flags, where any are asked for; else as it is, on any
     * forge.
     *
     * @throws {ForgeError} `unsupported` where any is asked for of GitHub or Forgejo
     *
     * @internal
     */
    flagging(forge: Forge, body: Members): Members {
        if (!this.#masked && !this.#raw && !this.#protected) {
            return body;
        }
        if (forge !== 'gitlab') {
            throw new ForgeError('unsupported');
        }
        return { ...body, masked: this.#masked, raw: this.#raw, protected: this.#protected };
    }
}

/**
 * Where `repository`'s variables are, below it.
 *
 * @internal
 */
export function variablesAt(repository: Repository): string {
    return repository.forge() === 'gitlab' ? '/variables' : '/actions/variables';
}

/**
 * Where `repository`'s variable `name` is, below it.
 *
 * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read
 *
 * @internal
 */
export function variableAt(repository: Repository, name: string): string {
    return `${variablesAt(repository)}/${segment(name)}`;
}

/** The request that sends `sent`, which holds a variable's value, to `tail` below `repository`. */
function sealed(
    repository: Repository,
    method: 'POST' | 'PUT' | 'PATCH',
    tail: string,
    sent: Members,
): HttpRequest {
    const body = Secret.of(bodyOf(sent));
    return repository.api().request(method, repository.url() + tail, body);
}

/**
 * The flow that lists `repository`'s variables.
 *
 * @internal
 */
export function variables(repository: Repository): Listing<Variable> {
    const forge = repository.forge();
    const asked = repository.api().readWithin().pageOn(forge);
    const size = String(forge === 'github' ? Math.min(asked, GITHUB_VARIABLES_PAGE) : asked);
    const first = `${repository.url()}${variablesAt(repository)}?${sizedBy(forge)}=${size}`;
    return new Listing(repository.api(), first, page);
}

/**
 * The flow that reads `repository`'s variable `name`.
 *
 * @internal
 */
export function variable(repository: Repository, name: string): Get<Variable> {
    const url = repository.url() + variableAt(repository, name);
    return new Get(repository.forge(), repository.api().request('GET', url), one);
}

/**
 * The flow that makes `repository`'s variable `name`, holding `value`, kept as `options` says.
 *
 * @internal
 */
export function createVariable(
    repository: Repository,
    name: string,
    value: string,
    options: VariableOptions,
): Making {
    const forge = repository.forge();
    let tail: string;
    let body: Members;
    if (forge === 'forgejo') {
        tail = variableAt(repository, name);
        body = { value };
    } else {
        segment(name);
        tail = variablesAt(repository);
        body = { [forge === 'gitlab' ? 'key' : 'name']: name, value };
    }
    return new Making(forge, sealed(repository, 'POST', tail, options.flagging(forge, body)));
}

/**
 * The flow that sets `repository`'s variable `name` to hold `value`, kept as `options` says.
 *
 * @internal
 */
export function updateVariable(
    repository: Repository,
    name: string,
    value: string,
    options: VariableOptions,
): Acting {
    const forge = repository.forge();
    const tail = variableAt(repository, name);
    const body = options.flagging(forge, { value });
    return new Acting(forge, sealed(repository, forge === 'github' ? 'PATCH' : 'PUT', tail, body));
}

/**
 * The flow that removes `repository`'s variable `name`.
 *
 * @internal
 */
export function deleteVariable(repository: Repository, name: string): Acting {
    const url = repository.url() + variableAt(repository, name);
    return new Acting(repository.forge(), repository.api().request('DELETE', url));
}
