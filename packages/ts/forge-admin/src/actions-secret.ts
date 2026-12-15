// CI secrets: the key a value is sealed to, whether one is set, and one written, its value held as
// a secret and sent in a sealed body; and a variable written as GitLab is asked to keep it.
//
// No forge shows a secret's value once it is written, so a secret is read by its name and when it
// was written alone. GitHub takes a value only sealed to the repository's public key, as
// libsodium's sealed box seals one, which the caller does, so no value is handed here; Forgejo
// takes the value itself; and GitLab, which keeps no secrets apart from its variables, keeps one
// as a masked variable.

import { base64, fromBase64 } from '@nightworksio/lunarlight-bytes';
import {
    Acting,
    type Flow,
    type Forge,
    ForgeError,
    Get,
    type HttpRequest,
    type HttpResponse,
    Listing,
    Making,
    type Moment,
    type Repository,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-forge';
import {
    type Members,
    type Page,
    type SentMembers,
    atAny,
    bodyOf,
    get,
    items,
    malformed,
    maybeText,
    members,
    needed,
    pageSize,
    root,
    segment,
    sizedBy,
    text,
} from '@nightworksio/lunarlight-forge/family';
import { Secret } from '@nightworksio/lunarlight-secret';

/** Where a repository's Actions secrets are, below it. */
const SECRETS = '/actions/secrets';

/** How many bytes a sealed box's public key is. */
const BOX_KEY_LENGTH = 32;

/** The public key a repository's secrets are sealed to before GitHub takes them, and its id. */
export class SecretKey {
    readonly #keyId: string;
    readonly #key: Uint8Array;

    private constructor(keyId: string, key: Uint8Array) {
        this.#keyId = keyId;
        this.#key = key;
    }

    /** @internal */
    static of(keyId: string, key: Uint8Array): SecretKey {
        return new SecretKey(keyId, key);
    }

    /** The id GitHub names the key by, which a sealed value is written with. */
    keyId(): string {
        return this.#keyId;
    }

    /** The key a value is sealed to: a sealed box's public key, its 32 bytes. */
    key(): Uint8Array {
        return this.#key.slice();
    }
}

/** An Actions secret, as a forge lists it: its name and when it was written, never its value. */
export class ActionsSecret {
    readonly #name: string;
    readonly #created: Moment | undefined;
    readonly #updated: Moment | undefined;

    private constructor(name: string, created: Moment | undefined, updated: Moment | undefined) {
        this.#name = name;
        this.#created = created;
        this.#updated = updated;
    }

    /** @internal */
    static of(
        name: string,
        created: Moment | undefined,
        updated: Moment | undefined,
    ): ActionsSecret {
        return new ActionsSecret(name, created, updated);
    }

    /** Its name, as the forge writes it, in upper case. */
    name(): string {
        return this.#name;
    }

    /** When it was made, where the forge says. */
    created(): Moment | undefined {
        return this.#created;
    }

    /** When it was last written, on GitHub, which alone says. */
    updated(): Moment | undefined {
        return this.#updated;
    }
}

/**
 * The key `body` holds.
 *
 * @throws {ForgeError} `malformed` where it is no key, or its key is not the base64 of a sealed
 *   box's public key
 */
function key(_: Forge, body: string): SecretKey {
    const found = members(root(body));
    const keyId = text(found, 'key_id');
    const bytes = fromBase64(text(found, 'key'));
    if (bytes?.length !== BOX_KEY_LENGTH) {
        throw malformed();
    }
    return SecretKey.of(keyId, bytes);
}

/** The secret `found` is, as GitHub and Forgejo write one. */
function secretIn(found: Members): ActionsSecret {
    return ActionsSecret.of(
        text(found, 'name'),
        atAny(maybeText(found, 'created_at')),
        atAny(maybeText(found, 'updated_at')),
    );
}

/** The secret `body` holds. */
function one(_: Forge, body: string): ActionsSecret {
    return secretIn(members(root(body)));
}

/** The secrets one page of `forge`'s lists, GitHub's as its `secrets`, and how many. */
function page(forge: Forge, body: string): Page<ActionsSecret> {
    const node = root(body);
    const listed = items(forge === 'github' ? needed(members(node), 'secrets') : node);
    return [listed.map((held) => secretIn(members(held))), listed.length];
}

/**
 * The flow that writes a secret, made where it is not there and replaced where it is, and reads
 * only whether the forge did: on GitLab the variable is replaced, and made where GitLab answers
 * that there is none to replace.
 *
 * Its requests are not said to be repeatable, though each writes the same value again.
 */
export class Putting implements Flow<undefined> {
    readonly #acting: Acting;
    readonly #first: HttpRequest;
    readonly #then: HttpRequest | undefined;
    #second = false;

    /**
     * The flow that sends `first`, and `then` where the forge answers `first` with `404`.
     *
     * @internal
     */
    constructor(forge: Forge, first: HttpRequest, then: HttpRequest | undefined) {
        this.#acting = new Acting(forge, first);
        this.#first = first;
        this.#then = then;
    }

    start(): HttpRequest {
        this.#second = false;
        return this.#first;
    }

    /**
     * @throws {ForgeError} `missing` where the repository is not there, or the token may not see
     *   it, and as the forge refuses otherwise
     */
    answer(response: HttpResponse): Step<undefined> {
        if (response.status === 404 && this.#then !== undefined && !this.#second) {
            this.#second = true;
            return { act: 'send', request: this.#then };
        }
        return this.#acting.answer(response);
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<undefined> {
        return run(this, send);
    }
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
    flagging(forge: Forge, body: SentMembers): SentMembers {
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
 * Where `repository`'s secret `name` is, below it.
 *
 * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read
 */
function secretAt(name: string): string {
    return `${SECRETS}/${segment(name)}`;
}

/** Where `repository`'s variables are, below it, as the core lists them. */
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

/** The request that sends `sent`, which holds a value, to `tail` below `repository`, sealed. */
function sealed(
    repository: Repository,
    method: 'POST' | 'PUT' | 'PATCH',
    tail: string,
    sent: SentMembers,
): HttpRequest {
    return repository.api().request(method, repository.url() + tail, Secret.of(bodyOf(sent)));
}

/**
 * Whether `repository` is on GitHub, the one forge whose secret's value is sealed by its caller.
 *
 * @throws {ForgeError} `unsupported` where it is not
 */
function sealing(repository: Repository): void {
    if (repository.forge() !== 'github') {
        throw new ForgeError('unsupported');
    }
}

/**
 * The flow that reads the public key `repository`'s GitHub secrets are sealed to: it, or nothing
 * where GitHub shows the token none.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which take a value as it is
 */
export function secretKey(repository: Repository): Get<SecretKey> {
    sealing(repository);
    return new Get('github', get(repository, `${SECRETS}/public-key`), key);
}

/**
 * The flow that reads `repository`'s GitHub secret `name`: its name and when it was written, or
 * nothing where there is none.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which read no secret by its name, and
 *   `bad_name` where `name` is empty, `.` or `..`, or longer than is read
 */
export function secret(repository: Repository, name: string): Get<ActionsSecret> {
    sealing(repository);
    return new Get('github', get(repository, secretAt(name)), one);
}

/**
 * The flow that lists `repository`'s Actions secrets, GitHub's and Forgejo's, each by its name and
 * when it was written.
 *
 * @throws {ForgeError} `unsupported` on GitLab, whose secrets are its variables, which the core's
 *   `Repository.variables` lists
 */
export function secrets(repository: Repository): Listing<ActionsSecret> {
    const forge = repository.forge();
    if (forge === 'gitlab') {
        throw new ForgeError('unsupported');
    }
    const size = String(pageSize(repository.api()));
    return new Listing(
        repository.api(),
        `${repository.url()}${SECRETS}?${sizedBy(forge)}=${size}`,
        page,
    );
}

/**
 * The flow that writes `repository`'s GitHub secret `name`, made or replaced, holding
 * `sealedValue`, its value sealed to the key `keyId` names, as `secretKey` reads it: sent in base64
 * in a `Secret` body.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, which take a value as it is, as
 *   `putSecret` sends one; `bad_name` where `name` is empty, `.` or `..`, or longer than is read;
 *   and `empty` where `keyId` or `sealedValue` is
 */
export function putSealedSecret(
    repository: Repository,
    name: string,
    keyId: string,
    sealedValue: Uint8Array,
): Acting {
    sealing(repository);
    const tail = secretAt(name);
    if (keyId === '' || sealedValue.length === 0) {
        throw new ForgeError('empty');
    }
    const sent = { encrypted_value: base64(sealedValue), key_id: keyId };
    return new Acting('github', sealed(repository, 'PUT', tail, sent));
}

/**
 * The flow that writes `repository`'s secret `name`, made or replaced, holding `value`, sent in a
 * `Secret` body: Forgejo's Actions secret, and on GitLab a variable masked in a job's log, read as
 * it is and handed to every job, which GitLab replaces, or makes where there is none.
 *
 * @throws {ForgeError} `unsupported` on GitHub, which takes a value only sealed, as
 *   `putSealedSecret` sends one; and `bad_name` where `name` is empty, `.` or `..`, or longer than
 *   is read
 */
export function putSecret(repository: Repository, name: string, value: Secret): Putting {
    const forge = repository.forge();
    const held = value.expose();
    if (forge === 'github') {
        throw new ForgeError('unsupported');
    }
    if (forge === 'forgejo') {
        return new Putting(
            forge,
            sealed(repository, 'PUT', secretAt(name), { data: held }),
            undefined,
        );
    }
    const kept = new VariableOptions().masked().raw();
    const replaced = kept.flagging(forge, { value: held });
    const made = kept.flagging(forge, { key: name, value: held });
    const first = sealed(repository, 'PUT', variableAt(repository, name), replaced);
    return new Putting(forge, first, sealed(repository, 'POST', variablesAt(repository), made));
}

/**
 * The flow that makes `repository`'s variable `name`, holding `value`, kept as `options` says on
 * GitLab, sent as a `Secret` body. One that is there is refused as `conflict` where the forge
 * answers `409`, as GitHub and Forgejo do.
 *
 * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read; and
 *   `unsupported` where an option is asked for of GitHub or Forgejo
 */
export function createVariableWith(
    repository: Repository,
    name: string,
    value: string,
    options: VariableOptions,
): Making {
    const forge = repository.forge();
    let tail: string;
    let body: SentMembers;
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
 * The flow that sets `repository`'s variable `name`, which is there, to hold `value`, and on GitLab
 * to be kept as `options` says, sent as a `Secret` body.
 *
 * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, or longer than is read; and
 *   `unsupported` where an option is asked for of GitHub or Forgejo
 */
export function updateVariableWith(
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
