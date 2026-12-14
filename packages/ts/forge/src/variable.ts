// A repository's CI variables: GitHub's Actions variables, GitLab's project variables and
// Forgejo's Actions variables, listed, read, written and removed.

import { utf8 } from '@nightworksio/lunarlight-bytes';
import type { Node } from '@nightworksio/lunarlight-json';
import { Secret, inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Page } from './account.ts';
import { type Members, bodyOf } from './body.ts';
import { Acting, Get } from './flow.ts';
import { type Forge, sizedBy } from './forge.ts';
import { Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { segment } from './names.ts';
import { atAny, items, maybeText, members, needed, root, text } from './read.ts';
import type { Repository } from './repository.ts';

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
            const found = members(node, ['name', 'value', 'created_at', 'updated_at']);
            const read = {
                name: text(found, 'name'),
                value: maybeText(found, 'value'),
                created: maybeText(found, 'created_at'),
                updated: maybeText(found, 'updated_at'),
            };
            return new Variable(read.name, read.value, atAny(read.created), atAny(read.updated));
        }
        const [name, value] = forge === 'gitlab' ? ['key', 'value'] : ['name', 'data'];
        const found = members(node, [name, value]);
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

/** The variables one page of `forge`'s lists, and how many: GitHub's as its `variables`. */
function page(forge: Forge, body: string): Page<Variable> {
    const node = root(body);
    const held = forge === 'github' ? needed(members(node, ['variables']), 'variables') : node;
    const listed = items(held);
    return [listed.map((one) => Variable.read(forge, one)), listed.length];
}

/** The variable `forge` answered with. */
function one(forge: Forge, body: string): Variable {
    return Variable.read(forge, root(body));
}

/** Where `repository`'s variables are, below it. */
function variablesAt(repository: Repository): string {
    return repository.forge() === 'gitlab' ? '/variables' : '/actions/variables';
}

/**
 * Where `repository`'s variable `name` is, below it.
 *
 * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read
 */
function variableAt(repository: Repository, name: string): string {
    return `${variablesAt(repository)}/${segment(name)}`;
}

/** The flow that sends `sent`, which holds a variable's value, to `tail` below `repository`. */
function sealed(
    repository: Repository,
    method: 'POST' | 'PUT' | 'PATCH',
    tail: string,
    sent: Members,
): Acting {
    const body = Secret.of(bodyOf(sent));
    const request = repository.api().request(method, repository.url() + tail, body);
    return new Acting(repository.forge(), request);
}

/**
 * The flow that lists `repository`'s variables.
 *
 * @internal
 */
export function variables(repository: Repository): Listing<Variable> {
    const forge = repository.forge();
    const size = String(repository.api().readWithin().pageOn(forge));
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
 * The flow that makes `repository`'s variable `name`, holding `value`.
 *
 * @internal
 */
export function createVariable(repository: Repository, name: string, value: string): Acting {
    const forge = repository.forge();
    if (forge === 'forgejo') {
        return sealed(repository, 'POST', variableAt(repository, name), { value });
    }
    segment(name);
    const named = forge === 'gitlab' ? 'key' : 'name';
    return sealed(repository, 'POST', variablesAt(repository), { [named]: name, value });
}

/**
 * The flow that sets `repository`'s variable `name` to hold `value`.
 *
 * @internal
 */
export function updateVariable(repository: Repository, name: string, value: string): Acting {
    const method = repository.forge() === 'github' ? 'PATCH' : 'PUT';
    return sealed(repository, method, variableAt(repository, name), { value });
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
