// Tokens, one-time codes and TOTP codes, which the wasm module mints and reads where it was given one that
// matches this package, and the package's own code otherwise. The two answer the same.
//
// Every key, token and code crosses beside the request as a secret, named in its JSON by its place,
// and every token and code the module makes comes back beside its answer the same way, so no
// credential is written into JSON either way. The random bytes a `jti`, a token or a code is drawn from
// are drawn here, from the caller's random or the host's, and handed beside the request, so the
// module draws nothing of its own. A draw that fails hands nothing, and the module refuses as
// `unrandom` at the step the package's own code would.

import {
    EARLIEST_TIMESTAMP_MILLIS,
    HOST_RANDOM,
    LATEST_TIMESTAMP_MILLIS,
    type Random,
    secondsOf,
    wellFormed,
} from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import type { Secret } from '@nightworksio/lunarlight-secret';
import { type PrivateKey, PublicKey, SharedKey } from '@nightworksio/lunarlight-crypto';
import {
    type Exports,
    type Holding,
    type Instant,
    type RequireWasm,
    type UseWasm,
    type WhyNot,
    dateOf,
    handoff,
    instantOf,
    opened,
    settled,
    through,
} from '@nightworksio/lunarlight-handoff';

import { JTI_BYTES, RANDOM_BYTES } from './bounds.ts';
import { DRAWN_BYTES, MOST_DRAWS } from './code.ts';
import { KINDS, type Kind, TokenError } from './error.ts';
import { Hash } from './hash.ts';
import { Token } from './token.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

/**
 * The version of this package. A module is used only where it carries the tokens at this version,
 * since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/** An answer of the module: at once, as the module gives it, or awaited all the same. */
type Answer = string | Promise<string>;

/** An answer that holds credentials, at once or awaited all the same. */
type Held = Holding | Promise<Holding>;

/**
 * What this package asks of the module. Each request and each answer is JSON, every key, token
 * and code is handed beside the request in `secrets`, and every token and code minted beside the
 * answer, as a `Holding`; a TOTP code is answered as its digits alone. A signature is made and
 * checked by the module's own code, which answers at once, and is awaited all the same.
 */
export interface Module extends Exports {
    readonly tokenMint: (request: string, random: Uint8Array, secrets: string[]) => Held;
    readonly tokenRead: (request: string, secrets: string[]) => Answer;
    readonly tokenRandom: (random: Uint8Array) => Holding;
    readonly tokenHash: (request: string, secrets: string[]) => string;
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
    'tokenHash',
    'codeMint',
    'codeKept',
    'codeHolds',
    'totpCode',
    'totpCheck',
]);

/**
 * Makes every token and code be minted, hashed and read through the wasm module from now on, where
 * it carries the tokens at this package's version, and answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them. A module that is
 * missing, not started, built without `token`, of another version or broken off is refused, and the
 * package's own code is used, which answers the same: {@link whyNot} says which of those it was. The
 * call made last decides, whichever settles first, and one that is refused puts the package's own
 * code back. With `required`, it is {@link requireWasm}.
 */
export const useWasm: UseWasm = taken.useWasm;

/**
 * Takes a module as {@link useWasm} does, and from now on requires one: where it is refused, this
 * rejects with a `ModuleRequired`, and so does every later call that finds none in use, so that the
 * package's own code never answers in the module's place, for as long as the package is loaded.
 */
export const requireWasm: RequireWasm = taken.requireWasm;

/** Why no module answers, in words for a log, or nothing where one does. */
export const whyNot: WhyNot = taken.whyNot;

/**
 * The module tokens and codes are handed to, or nothing where the package's own code answers.
 * @internal
 *
 * @throws `ModuleRequired` where a module is required and none is in use.
 */
export const handed: () => Module | undefined = taken.module;

/** The package's refusal for the module's of `kind`, or nothing where the kind is none of its own. */
function refusal(kind: string): TokenError | undefined {
    return KINDS.includes(kind as Kind) ? new TokenError(kind as Kind) : undefined;
}

/** What `call` asks of `asked` answers, read as JSON, or the package's own refusal. */
async function asking<T>(asked: Module, call: () => Answer): Promise<T> {
    return JSON.parse(await settled(asked, call, refusal)) as T;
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

/**
 * The moment `clock` reads, as the module is handed one. A date past either end of what a timestamp
 * of the Rust crate holds is that end, and one that is no time the last: a token is minted at
 * neither end, and one read at the last has expired, as the package's own code answers.
 */
function told(clock: Clock): Instant {
    const now = clock.now().getTime();
    const at = Number.isNaN(now) ? LATEST_TIMESTAMP_MILLIS : now;
    const last = Math.min(at, LATEST_TIMESTAMP_MILLIS);
    return instantOf(new Date(Math.max(last, EARLIEST_TIMESTAMP_MILLIS)));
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
        now: told(clock),
    };
    const jti = drawn(random, JTI_BYTES);
    // The token is read from beside the answer straight into its `Token`, and held nowhere else.
    const answer = opened(
        await settled(asked, () => asked.tokenMint(JSON.stringify(request), jti, secrets), refusal),
    );
    return {
        token: new Token(String(answer['token'])),
        hash: Hash.read(String(answer['hash'])),
        issued: dateOf(answer['issued'] as Instant),
        expires: dateOf(answer['expires'] as Instant),
    };
}

/** What a token read through the module says. @internal */
export interface Read {
    readonly key_id: string;
    readonly purpose: string;
    readonly issued: Instant;
    readonly expires: Instant;
    readonly subject: string | null;
    readonly issuer: string | null;
    readonly hash: string;
    readonly until: Instant;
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
        now: told(clock),
        token: lent(presented, secrets),
    };
    return asking(asked, () => asked.tokenRead(JSON.stringify(request), secrets));
}

/** A token of random bytes alone, through the module, as `Token.random` says. @internal */
export function randomToken(asked: Module, random: Random = HOST_RANDOM): Token {
    const bytes = drawn(random, RANDOM_BYTES);
    const holding = through(asked, () => asked.tokenRandom(bytes), refusal);
    bytes.fill(0);
    return new Token(String(opened(holding)['token']));
}

/** The hash of `token`, as the module writes it, as `Hash.of` says. @internal */
export function hashed(asked: Module, token: string): string {
    const request = JSON.stringify({ token: { secret: 0 } });
    return JSON.parse(through(asked, () => asked.tokenHash(request, [token]), refusal)) as string;
}

/** Whether `token` is the one the hash `written` was kept of, as `Hash.holds` says. @internal */
export function hashHolds(asked: Module, written: string, token: string): boolean {
    const request = JSON.stringify({ token: { secret: 0 }, written });
    return JSON.parse(through(asked, () => asked.tokenHash(request, [token]), refusal)) as boolean;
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
            await settled(
                asked,
                () => asked.codeMint(JSON.stringify(request), bytes, secrets),
                refusal,
            ),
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
    return asking(asked, () => asked.codeKept(JSON.stringify(request), secrets));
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
    return asking(asked, () => asked.codeHolds(JSON.stringify(request), secrets));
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
    // `Totp.code` refused any step that is no whole number up to `MOST_TOTP_STEP` before asking.
    const request = { ...totping(secret, digits, secrets), step };
    return settled(asked, () => asked.totpCode(JSON.stringify(request), secrets), refusal);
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
    const now = clock.now();
    // `Totp.check` refused any `after` that is no whole number up to `MOST_TOTP_STEP` before
    // asking, so no step taken is left out of the request, which would take every code again:
    // only one never taken is, as JSON writes nothing of what is undefined.
    const request = {
        ...totping(secret, digits, secrets),
        // A clock that reads no moment there is has the module hold no code, as before 1970.
        now: instantOf(secondsOf(now) === undefined ? new Date(-1000) : now),
        presented: lent(presented, secrets),
        after,
    };
    const held = await asking<number | null>(asked, () =>
        asked.totpCheck(JSON.stringify(request), secrets),
    );
    return held ?? undefined;
}
