// The public calls, which the wasm module answers where it was given one that matches this package,
// and the package's own code otherwise. The two answer the same.

import { type Scheme, type Vendor, row } from './catalogue.ts';
import { type Delivery, exposed } from './delivery.ts';
import { IdToken, type IdTokenCheck, checkIdToken as ownCheck, rulesOf } from './id-token.ts';
import { type TokenDelivery, verifyToken as ownToken } from './openid.ts';
import { KINDS, type Kind, Refused } from './refused.ts';
import { type Seen, type Verified, once as ownOnce } from './verified.ts';
import { verify as ownVerify } from './verify.ts';

/**
 * The version of this package. A module is used only where it carries the verifier at this version,
 * since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/** What this package asks of the module. Each request is JSON. */
interface Module {
    readonly versions: () => string;
    readonly verify: (request: string, body: Uint8Array) => Handle;
    readonly verifyToken: (request: string) => Handle;
    readonly checkIdToken: (request: string) => Checked;
    readonly once: (verified: Handle, seen: Seen, until: string) => Promise<unknown>;
}

/** A delivery the module verified, which it alone can accept once. */
interface Handle {
    proven(): string;
}

/** An ID token the module checked, which says what it carries when asked. */
interface Checked {
    said(): string;
    claim(name: string): string | undefined;
    verified(): Handle;
}

/**
 * The earliest and the latest instant the module names: those of the Rust crate's clock, about the
 * years -9999 and 9999.
 */
const EARLIEST = '-009999-01-02T01:59:59Z';
const LATEST = '9999-12-30T22:00:00.999Z';
const [FIRST, LAST] = [Date.parse(EARLIEST), Date.parse(LATEST)];

let module: Module | undefined;

/** The module's delivery behind each one it verified, which `once` hands back to it. */
const handles = new WeakMap<Verified, Handle>();

/**
 * Makes {@link verify}, {@link verifyToken}, {@link checkIdToken} and {@link once} use the wasm module from now on, where it
 * carries the verifier at this package's version, and answers whether they do.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('@nightworksio/lunarlight-wasm')`. A module that is missing, not started, built without the
 * verifier or of another version is refused, and the package's own code is used, which answers the
 * same. The last module given decides: one that is refused puts the package's own code back.
 */
export async function useWasm(given: unknown): Promise<boolean> {
    module = undefined;
    try {
        module = matching(await given);
    } catch {
        // A module that cannot be loaded or asked is one that is refused.
    }
    return module !== undefined;
}

function matching(given: unknown): Module | undefined {
    const candidate = given as Partial<Module> | null | undefined;
    const exported = [
        candidate?.versions,
        candidate?.verify,
        candidate?.verifyToken,
        candidate?.checkIdToken,
        candidate?.once,
    ];
    if (!exported.every((one) => typeof one === 'function')) {
        return undefined;
    }
    const versions = JSON.parse((candidate as Module).versions()) as Record<string, unknown> | null;
    return versions?.['webhook'] === VERSION ? (candidate as Module) : undefined;
}

/**
 * Verifies that `delivery` is from the vendor `scheme` names or describes.
 *
 * What was proven is in the answer, and it is not the same for every vendor: see
 * {@link Verified}.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export async function verify(scheme: Vendor | Scheme, delivery: Delivery): Promise<Verified> {
    if (module === undefined) {
        return ownVerify(scheme, delivery);
    }
    // A name that is no vendor is refused as the package's own code refuses it.
    row(scheme);
    const body = bytes(delivery.body);
    const request = {
        ...(typeof scheme === 'string' ? { vendor: scheme } : { scheme: described(scheme) }),
        headers: Array.from(delivery.headers, ([name, value]) => [name, value]),
        // The one request that carries the keys, which goes to the module and nowhere else.
        keys: delivery.keys.map((key) => ({ secret: exposed(key), id: key.id })),
        now: instant(delivery.now),
        method: delivery.sent?.method,
        url: delivery.sent?.url,
    };
    const asked = module;
    return kept(through(() => asked.verify(JSON.stringify(request), body)));
}

/**
 * Verifies that the token a delivery carries is the expected one, signed by its issuer.
 *
 * The token says who sent the delivery and nothing of its body, so the proof is `presented`,
 * and the same token comes with many deliveries. A message is known by the id in its body.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export async function verifyToken(delivery: TokenDelivery): Promise<Verified> {
    if (module === undefined) {
        return ownToken(delivery);
    }
    const request = {
        headers: Array.from(delivery.headers, ([name, value]) => [name, value]),
        // Keys that are not there are none, which is what JSON says with `null`.
        jwks: delivery.jwks ?? null,
        audience: delivery.audience,
        email: delivery.email,
        issuers: delivery.issuers,
        now: instant(delivery.now),
    };
    const asked = module;
    return kept(through(() => asked.verifyToken(JSON.stringify(request))));
}

/**
 * The ID token `check` presents, where one of its keys signed it and it says what its rules ask.
 *
 * The proof is `presented`: a token says who presented it, and nothing of what came with it. Its
 * id is `openid:` and the SHA-256 of what it signs, in hex, so that {@link once} can refuse it a
 * second time.
 *
 * @throws {@link Refused}, which says why the token is refused, and `TypeError` where its rules
 * cannot be read.
 */
export async function checkIdToken(check: IdTokenCheck): Promise<IdToken> {
    if (module === undefined) {
        return ownCheck(check);
    }
    // Rules that cannot be read are refused as the package's own code refuses them.
    const rules = rulesOf(check);
    const request = {
        token: check.token,
        // Keys that are not there are none, which is what JSON says with `null`.
        jwks: check.jwks ?? null,
        issuers: rules.issuers,
        audiences: rules.audiences,
        party: rules.party,
        nonce: rules.nonce,
        algorithms: rules.algorithms,
        leeway: rules.leeway,
        max_age: rules.maxAge,
        lifetime: rules.lifetime,
        claims: Object.fromEntries(rules.claims),
        now: instant(check.now),
    };
    const asked = module;
    const checked = through(() => asked.checkIdToken(JSON.stringify(request)));
    const { issuer, subject } = JSON.parse(checked.said()) as {
        readonly issuer: string;
        readonly subject: string;
    };
    const claim = (name: string) => checked.claim(name) ?? undefined;
    return new IdToken(issuer, subject, claim, kept(checked.verified()));
}

/**
 * The delivery, unless `seen` was told of it before.
 *
 * It is remembered until `until`, and never for less long than its signed time is accepted.
 * For a vendor that signs no time, a captured delivery is refused for exactly as long as it
 * is remembered.
 *
 * A delivery is remembered before it is handled. A handler that fails has to try again on its
 * own: the vendor's next attempt is refused where its signed id, or all it signs, is the same.
 *
 * @throws {@link Refused} where the delivery was accepted before, where nothing says which
 * delivery it is, and where the store fails: a delivery that may be a replay is not accepted.
 * What a store fails with is the store's to log, because it may name a password.
 * @throws `TypeError` where `until` is no time.
 */
export async function once(verified: Verified, seen: Seen, until: Date): Promise<Verified> {
    const last = until.getTime();
    if (Number.isNaN(last)) {
        throw new TypeError('a delivery is remembered until a time, and this is none');
    }
    const handle = module === undefined ? undefined : handles.get(verified);
    if (module === undefined || handle === undefined) {
        // One the module did not verify is the package's own to accept, as it answers the same.
        return ownOnce(verified, seen, until);
    }
    // Past what the module names, a delivery is remembered as long as it names.
    const named = last < FIRST ? EARLIEST : last > LAST ? LATEST : until.toISOString();
    try {
        await module.once(handle, seen, named);
    } catch (error) {
        throw translated(error);
    }
    return verified;
}

/** The body, which a framework may have made something else of than its types say. */
function bytes(body: unknown): Uint8Array {
    if (!ArrayBuffer.isView(body)) {
        throw new TypeError('the body of a delivery is verified as the bytes that were received');
    }
    return new Uint8Array(body.buffer, body.byteOffset, body.byteLength);
}

/** A scheme of one's own, with the fields of its kind and no others. */
function described(scheme: Scheme): object {
    return scheme.kind === 'body'
        ? {
              kind: scheme.kind,
              header: scheme.header,
              prefix: scheme.prefix,
              hash: scheme.hash,
              encoding: scheme.encoding,
          }
        : { kind: scheme.kind, header: scheme.header };
}

/**
 * `now` as the module reads it. One it cannot name, or that is no time, is the earliest it names,
 * which every signed time is outside the tolerance of, as the package's own code finds it.
 */
function instant(now: Date): string {
    const at = now.getTime();
    return at >= FIRST && at <= LAST ? now.toISOString() : EARLIEST;
}

/** What `handle` proves, kept beside it for `once`. */
function kept(handle: Handle): Verified {
    const { proof, id, until } = JSON.parse(handle.proven()) as {
        readonly proof: Verified['proof'];
        readonly id: string | null;
        readonly until: string | null;
    };
    const verified: Verified = { proof, id, until: until === null ? null : new Date(until) };
    handles.set(verified, handle);
    return verified;
}

function through<T>(call: () => T): T {
    try {
        return call();
    } catch (error) {
        throw translated(error);
    }
}

/** What the package's own code throws for what the module threw. */
function translated(error: unknown): unknown {
    const thrown = error as { readonly kind?: unknown; readonly message?: unknown } | null;
    const kind = thrown?.kind;
    const said = String(thrown?.message);
    if (kind === 'request') {
        return new TypeError(said);
    }
    if (!KINDS.some((one) => one === kind)) {
        return error;
    }
    // The header a refusal names, which the package's own words put in their own place.
    const what = WHAT.map((form) => form.exec(said)?.[1]).find((one) => one !== undefined);
    return new Refused(kind as Kind, what);
}

/** How the module names the part of a delivery a refusal is about. */
const WHAT: readonly RegExp[] = [
    /^the delivery carries no (.+)$/,
    /^the delivery carries (.+) more than once$/,
    /^the delivery's (.+) is not in its form$/,
    /^the token carries no accepted value of the claim (.+)$/,
];
