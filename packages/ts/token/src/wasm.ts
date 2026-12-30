// Tokens, one-time codes and TOTP codes, which the wasm module mints and reads where it was given one that
// matches this package, and the package's own code otherwise. The two answer the same.
//
// Every key, token and code crosses beside the request as a secret, named in its JSON by its place,
// and every token and code the module makes comes back beside its answer the same way, so no
// credential is written into JSON either way. The random bytes a `jti`, a token or a code is drawn from
// are drawn here, from the caller's random or the host's, and handed beside the request, so the
// module draws nothing of its own. A draw that fails hands nothing, and the module refuses as
// `unrandom` at the step the package's own code would.

import { HOST_RANDOM, type Random, wellFormed } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import type { Secret } from '@nightworksio/lunarlight-secret';
import { type PrivateKey, PublicKey, SharedKey, base64url } from '@nightworksio/lunarlight-crypto';
import { Fault, handoff, through, translated } from '@nightworksio/lunarlight-handoff';

import { JTI_BYTES, RANDOM_BYTES } from './bounds.ts';
import { DRAWN_BYTES, MOST_DRAWS } from './code.ts';
import { KINDS, type Kind, TokenError } from './error.ts';
import { at } from './format.ts';
import { Hash } from './hash.ts';
import { Token } from './token.ts';

/**
 * The version of this package. A module is used only where it carries the tokens at this version,
 * since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/** An answer of the module: at once, as the module gives it, or awaited all the same. */
type Answer = string | Promise<string>;

/**
 * What the module answers where it made a credential: its JSON, which names each by its place,
 * `{ "secret": n }`, and the credentials beside it, in `secrets`.
 */
export interface Holding {
    readonly json: string;
    readonly secrets: readonly string[];
}

/** An answer that holds credentials, at once or awaited all the same. */
type Held = Holding | Promise<Holding>;

/**
 * What this package asks of the module. Each request and each answer is JSON, every key, token
 * and code is handed beside the request in `secrets`, and every token and code minted beside the
 * answer, as a {@link Holding}; a TOTP code is answered as its digits alone. A signature is made and checked by the
 * module's own code, which answers at once, and is awaited all the same.
 */
export interface Module {
    readonly versions: () => string;
    readonly tokenMint: (request: string, random: Uint8Array, secrets: string[]) => Held;
    readonly tokenRead: (request: string, secrets: string[]) => Answer;
    readonly tokenRandom: (random: Uint8Array) => Holding;
    readonly codeMint: (request: string, random: Uint8Array, secrets: string[]) => Held;
    readonly codeKept: (request: string, secrets: string[]) => Answer;
    readonly codeHolds: (request: string, secrets: string[]) => Answer;
    readonly totpCode: (request: string, secrets: string[]) => Answer;
    readonly totpCheck: (request: string, secrets: string[]) => Answer;
}

const taken = handoff<Module>('token', VERSION, [
    'tokenMint',
    'tokenRead',
    'tokenRandom',
    'codeMint',
    'codeKept',
    'codeHolds',
    'totpCode',
    'totpCheck',
]);

/**
 * Makes every token and code be minted and read through the wasm module from now on, where it
 * carries the tokens at this package's version, and answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them. A module that is
 * missing, not started, built without `token` or of another version is refused, and the package's
 * own code is used, which answers the same: {@link whyNot} says which of those it was. The call made
 * last decides, whichever settles first, and one that is refused puts the package's own code back.
 *
 * With `required`, it is {@link requireWasm}: a module that is refused rejects with a
 * `ModuleRequired`, and the package's own code never answers from then on.
 */
export async function useWasm(
    given: unknown,
    options?: { readonly required?: boolean },
): Promise<boolean> {
    if (options?.required === true) {
        await taken.require(given);
        return true;
    }
    return taken.use(given);
}

/**
 * Takes `given` as {@link useWasm} does, and from now on requires a module: where it is refused,
 * this rejects with a `ModuleRequired`, and so does every later call that finds none in use, so
 * that the package's own code never answers in the module's place. The requirement stays for as
 * long as the package is loaded, whatever is given after.
 */
export async function requireWasm(given: unknown): Promise<void> {
    await taken.require(given);
}

/** Why the package's own code answers and no module, in words for a log, or nothing where one does. */
export function whyNot(): string | undefined {
    return taken.whyNot();
}

/**
 * The module tokens and codes are handed to, or nothing where the package's own code answers.
 * @internal
 *
 * @throws `ModuleRequired` where a module is required and none is in use.
 */
export function handed(): Module | undefined {
    return taken.module();
}

/** The package's refusal for the module's of `kind`, or nothing where the kind is none of its own. */
function refusal(kind: string): TokenError | undefined {
    return KINDS.includes(kind as Kind) ? new TokenError(kind as Kind) : undefined;
}

/** What `call` answers, read as JSON, or the package's own refusal for what the module threw. */
async function asking<T>(call: () => Answer): Promise<T> {
    try {
        return JSON.parse(await call()) as T;
    } catch (error) {
        throw translated(error, refusal);
    }
}

/** What `call` answers, as it is, or the package's own refusal for what the module threw. */
async function told<T>(call: () => T | Promise<T>): Promise<T> {
    try {
        return await call();
    } catch (error) {
        throw translated(error, refusal);
    }
}

/**
 * The fields of `holding`'s JSON, each credential it names by its place, `{ "secret": n }`, read
 * from beside it as its text.
 */
function opened(holding: Holding): Answered {
    const fields = JSON.parse(holding.json) as Record<string, unknown>;
    return Object.fromEntries(
        Object.entries(fields).map(([name, value]) => [name, placed(value, holding.secrets)]),
    );
}

/**
 * `value`, or the credential at the place it names among `secrets` where it names one. A place
 * with none is the module's fault, never a credential of no text.
 */
function placed(value: unknown, secrets: readonly string[]): unknown {
    if (typeof value === 'object' && value !== null && 'secret' in value) {
        const secret = secrets[Number((value as { readonly secret: unknown }).secret)];
        if (secret === undefined) {
            throw new Fault();
        }
        return secret;
    }
    return value;
}

/** `count` bytes from `random`, or none where it has none to give. */
function drawn(random: Random, count: number): Uint8Array<ArrayBuffer> {
    const bytes = new Uint8Array(count);
    try {
        random(bytes);
    } catch {
        return new Uint8Array();
    }
    return bytes;
}

/** As many draws of a code as `random` gives, up to the most a code makes. */
function draws(random: Random): Uint8Array<ArrayBuffer> {
    const all = new Uint8Array(DRAWN_BYTES * MOST_DRAWS);
    let given = 0;
    while (given < MOST_DRAWS) {
        const one = drawn(random, DRAWN_BYTES);
        if (one.length === 0) {
            break;
        }
        all.set(one, given * DRAWN_BYTES);
        one.fill(0);
        given++;
    }
    return all.slice(0, given * DRAWN_BYTES);
}

/** The JWK of a shared key, as the module reads one. */
function sharedJwk(key: SharedKey): string {
    const bytes = key.exposeBytes();
    const written = JSON.stringify({ kty: 'oct', k: base64url(bytes) });
    bytes.fill(0);
    return written;
}

/** `value` handed beside the request, and its place there. */
function lent(value: string, secrets: string[]): { readonly secret: number } {
    secrets.push(value);
    return { secret: secrets.length - 1 };
}

/**
 * `text` as the module can be handed it: one that has half a character is no text in the module,
 * which refuses the request whole, so it is handed as none, which is refused as what it is.
 */
function handable(text: string): string {
    return wellFormed(text) === text ? text : '';
}

/** The moment `clock` reads in milliseconds, one before 1970 where it reads no time. */
function millis(clock: Clock): number {
    const now = clock.now().getTime();
    return Number.isFinite(now) ? now : -1000;
}

/** Mints a token through the module, as `Signing.mint` says. @internal */
export async function minted(
    asked: Module,
    id: string,
    key: SharedKey | PrivateKey,
    clock: Clock,
    mint: {
        readonly purpose: string;
        readonly lasts: number;
        readonly subject?: string | undefined;
        readonly issuer?: string | undefined;
        readonly audience?: string | undefined;
    },
    random: Random = HOST_RANDOM,
): Promise<{ token: Token; hash: Hash; issued: Date; expires: Date }> {
    const secrets: string[] = [];
    const lasts = Math.floor(mint.lasts);
    const request = {
        signing:
            key instanceof SharedKey
                ? { id, jwk: lent(sharedJwk(key), secrets) }
                : { id, pem: lent(key.toPem().expose(), secrets) },
        purpose: handable(mint.purpose),
        // A number no token lasts is refused as one that lasts none.
        lasts: Number.isSafeInteger(lasts) ? Math.max(lasts, 0) : 0,
        subject: mint.subject === undefined ? undefined : handable(mint.subject),
        issuer: mint.issuer === undefined ? undefined : handable(mint.issuer),
        audience: mint.audience === undefined ? undefined : handable(mint.audience),
        now: millis(clock),
    };
    const jti = drawn(random, JTI_BYTES);
    // The token is read from beside the answer straight into its `Token`, and held nowhere else.
    const answer = opened(await told(() => asked.tokenMint(JSON.stringify(request), jti, secrets)));
    return {
        token: new Token(String(answer['token'])),
        hash: Hash.read(String(answer['hash'])),
        issued: at(Number(answer['issued'])),
        expires: at(Number(answer['expires'])),
    };
}

/** What the module answers of a token it made: the token, its hash and its times, by name. */
type Answered = Readonly<Record<string, unknown>>;

/** What a token read through the module says. @internal */
export interface Read {
    readonly key_id: string;
    readonly purpose: string;
    readonly issued: number;
    readonly expires: number;
    readonly subject: string | null;
    readonly issuer: string | null;
    readonly hash: string;
    readonly until: number;
}

/** Reads a token through the module, as `Keys.read` says. @internal */
export function read(
    asked: Module,
    keys: readonly (readonly [string, SharedKey | PublicKey])[],
    clock: Clock,
    presented: string,
    expect: {
        readonly purpose: string;
        readonly leeway: number;
        readonly issuer?: string | undefined;
        readonly audience?: string | undefined;
    },
): Promise<Read> {
    const secrets: string[] = [];
    const request = {
        keys: keys.map(([id, key]) => ({
            id,
            // An Ed25519 key, the only public key a token is read under, always writes its JWK.
            jwk: lent(key instanceof SharedKey ? sharedJwk(key) : String(key.toJwk()), secrets),
        })),
        purpose: handable(expect.purpose),
        leeway: expect.leeway,
        issuer: expect.issuer === undefined ? undefined : handable(expect.issuer),
        audience: expect.audience === undefined ? undefined : handable(expect.audience),
        now: millis(clock),
        token: lent(presented, secrets),
    };
    return asking(() => asked.tokenRead(JSON.stringify(request), secrets));
}

/** A token of random bytes alone, through the module, as `Token.random` says. @internal */
export function randomToken(asked: Module, random: Random = HOST_RANDOM): Token {
    const bytes = drawn(random, RANDOM_BYTES);
    const holding = through(() => asked.tokenRandom(bytes), refusal);
    bytes.fill(0);
    return new Token(String(opened(holding)['token']));
}

/** The request of codes under `key` of `digits` digits, for `purpose` and `subject`. */
function coding(
    key: SharedKey,
    digits: number,
    purpose: string,
    subject: string,
    secrets: string[],
): Record<string, unknown> {
    return {
        key: lent(sharedJwk(key), secrets),
        digits,
        purpose: handable(purpose),
        subject: handable(subject),
    };
}

/** A code minted through the module, as `Codes.mint` says: the code and its kept form. @internal */
export async function codeMinted(
    asked: Module,
    key: SharedKey,
    digits: number,
    purpose: string,
    subject: string,
    random: Random = HOST_RANDOM,
): Promise<{ readonly code: string; readonly kept: string }> {
    const secrets: string[] = [];
    const request = coding(key, digits, purpose, subject, secrets);
    const bytes = draws(random);
    try {
        const answer = opened(
            await told(() => asked.codeMint(JSON.stringify(request), bytes, secrets)),
        );
        return { code: String(answer['code']), kept: String(answer['kept']) };
    } finally {
        bytes.fill(0);
    }
}

/** What is kept of a code, through the module, as `Codes.kept` says. @internal */
export function codeKept(
    asked: Module,
    key: SharedKey,
    digits: number,
    purpose: string,
    subject: string,
    code: string,
): Promise<string> {
    const secrets: string[] = [];
    const request = {
        ...coding(key, digits, purpose, subject, secrets),
        code: lent(code, secrets),
    };
    return asking(() => asked.codeKept(JSON.stringify(request), secrets));
}

/** Whether a code holds, through the module, as `Codes.holds` says. @internal */
export function codeHolds(
    asked: Module,
    key: SharedKey,
    digits: number,
    kept: string,
    purpose: string,
    subject: string,
    presented: string,
): Promise<boolean> {
    const secrets: string[] = [];
    const request = {
        ...coding(key, digits, purpose, subject, secrets),
        kept,
        presented: lent(presented, secrets),
    };
    return asking(() => asked.codeHolds(JSON.stringify(request), secrets));
}

/** The request of a TOTP secret of `digits` digits, the secret lent as its base32. */
function totping(secret: Secret, digits: number, secrets: string[]): Record<string, unknown> {
    return { secret: lent(secret.expose(), secrets), digits };
}

/** The TOTP code of `step`, through the module, as `Totp.code` says. @internal */
export function totpCoded(
    asked: Module,
    secret: Secret,
    digits: number,
    step: number,
): Promise<string> {
    const secrets: string[] = [];
    // `Totp.code` refused any step that is no whole number up to `TOTP_MOST_STEP` before asking.
    const request = { ...totping(secret, digits, secrets), step };
    return told(() => asked.totpCode(JSON.stringify(request), secrets));
}

/** The step a presented TOTP code holds at, through the module, as `Totp.check` says. @internal */
export async function totpChecked(
    asked: Module,
    secret: Secret,
    digits: number,
    clock: Clock,
    presented: string,
    after: number | undefined,
): Promise<number | undefined> {
    const secrets: string[] = [];
    // `Totp.check` refused any `after` that is no whole number up to `TOTP_MOST_STEP` before
    // asking, so no step taken is left out of the request, which would take every code again:
    // only one never taken is, as JSON writes nothing of what is undefined.
    const request = {
        ...totping(secret, digits, secrets),
        now: millis(clock),
        presented: lent(presented, secrets),
        after,
    };
    const held = await asking<number | null>(() =>
        asked.totpCheck(JSON.stringify(request), secrets),
    );
    return held ?? undefined;
}
