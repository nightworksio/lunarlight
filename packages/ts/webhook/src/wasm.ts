// The public calls, which the wasm module answers where it was given one that matches this package,
// and the package's own code otherwise. The two answer the same.

import { sameAscii } from '@nightworksio/lunarlight-bytes';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { nameOf } from '@nightworksio/lunarlight-crypto';
import {
    type Detail,
    handoff,
    through as handed,
    translated,
} from '@nightworksio/lunarlight-handoff';

import {
    type BotFrameworkDelivery,
    BotFrameworkEndorsement,
    botFrameworkCheck,
    cloudOf,
    endorsement as ownEndorsement,
} from './bot-framework.ts';
import { type Scheme, type Vendor, row } from './catalogue.ts';
import { instant, nearest } from './clock.ts';
import { type Delivery, type Received, exposed, mostOf, toleranceOf } from './delivery.ts';
import {
    IdToken,
    type IdTokenCheck,
    type IdTokenScreen,
    type ScreenedIdToken,
    checkIdToken as ownCheck,
    rulesOf,
    screenIdToken as ownScreen,
} from './id-token.ts';
import { SCHEME, type TokenDelivery, verifyToken as ownToken } from './openid.ts';
import { KINDS, type Kind, Refused, TIMING_NAMES } from './refused.ts';
import {
    type Outgoing,
    PrivateKey,
    type SendingKey,
    type SignedHeaders,
    UNSIGNED_KINDS,
    type UnsignedKind,
    Unsigned,
    sign as ownSign,
    bodyOf,
} from './sign.ts';
import {
    type Seen,
    type Verified,
    once as ownOnce,
    release as ownRelease,
    unkept,
} from './verified.ts';
import { verify as ownVerify } from './verify.ts';

/**
 * The version of this package. A module is used only where it carries the verifier at this version,
 * since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/**
 * What this package asks of the module. Each request is JSON, and every credential it carries, a
 * key, a token or a header that carries one, is handed beside it in `secrets`, the request naming
 * each by its place there: the module holds it as a secret from there, and no credential is written
 * into JSON.
 */
interface Module {
    readonly versions: () => string;
    readonly verify: (request: string, body: Uint8Array, secrets: string[]) => Handle;
    readonly verifyToken: (request: string, secrets: string[]) => Handle;
    readonly once: (
        verified: Handle,
        seen: Pick<Seen, 'insert'>,
        until: string,
    ) => Promise<unknown>;
    readonly release: (verified: Handle, seen: Pick<Seen, 'release'>) => Promise<unknown>;
}

/**
 * What this package asks of a module that checks an ID token, and screens one with no key. The
 * check is a part of the engine a build may leave out, `webhook-id-token`, so that a Worker that
 * verifies vendors' deliveries carries no rules and no claim patterns.
 */
interface IdTokens {
    readonly checkIdToken: (request: string, secrets: string[]) => Checked;
    readonly screenIdToken: (request: string, secrets: string[]) => string;
    readonly checkBotFramework: (request: string, secrets: string[]) => Checked;
    readonly botFrameworkEndorsement: (jwks: string, channel: string) => string;
}

/**
 * What this package asks of a module that signs. Signing is a part of the engine a build may leave
 * out, `webhook-sign`, so that a Worker that only verifies carries no signer.
 */
interface Signing {
    readonly sign: (request: string, body: Uint8Array, secrets: string[]) => string;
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

const taken = handoff<Module>('webhook', VERSION, ['verify', 'verifyToken', 'once', 'release']);

/** The module that checks an ID token, which a module that verifies may not be: see {@link IdTokens}. */
const checking = handoff<IdTokens>('webhook-id-token', VERSION, [
    'checkIdToken',
    'screenIdToken',
    'checkBotFramework',
    'botFrameworkEndorsement',
]);

/** The module that signs, which a module that verifies may not be: see {@link Signing}. */
const signing = handoff<Signing>('webhook-sign', VERSION, ['sign']);

/** The module's delivery behind each one it verified, which `once` hands back to it. */
const handles = new WeakMap<Verified, Handle>();

/**
 * Makes {@link verify}, {@link verifyToken} and {@link once} use the wasm module from now on, where it
 * carries the verifier at this package's version, and answers whether they do. {@link checkIdToken}
 * and {@link screenIdToken} use it too where it carries the check of an ID token, and {@link sign}
 * where it carries the signer, each of which a build may leave out: {@link whyNotCheckingIdTokens}
 * and {@link whyNotSigning} say why they do not.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('@nightworksio/lunarlight-wasm')`. A module that is missing, not started, built without the
 * verifier or of another version is refused, and the package's own code is used, which answers the
 * same: {@link whyNot} says which of those it was. The call made last decides, whichever settles
 * first, and one that is refused puts the package's own code back.
 *
 * With `required`, it is {@link requireWasm}.
 */
export async function useWasm(
    given: unknown,
    options?: { readonly required?: boolean },
): Promise<boolean> {
    if (options?.required === true) {
        await requireWasm(given);
        return true;
    }
    const [verifies] = await Promise.all([
        taken.use(given),
        checking.use(given),
        signing.use(given),
    ]);
    return verifies;
}

/**
 * Takes `given` as {@link useWasm} does, and from now on requires a module, so that the package's own
 * code never answers in the module's place, for as long as the package is loaded, whatever is given
 * after.
 *
 * It rejects with a `ModuleRequired` where the verifier is refused. The check of an ID token and the
 * signer are required too, and a build may leave them out: where the module carries none, it is not
 * refused for that, and {@link checkIdToken}, {@link screenIdToken} or {@link sign} throws a
 * `ModuleRequired` when called, which {@link whyNotCheckingIdTokens} and {@link whyNotSigning} say
 * beforehand.
 */
export async function requireWasm(given: unknown): Promise<void> {
    await Promise.all([
        taken.require(given),
        // What a build may leave out throws where it is called, and not here.
        checking.require(given).catch(() => undefined),
        signing.require(given).catch(() => undefined),
    ]);
}

/** Why the package's own code answers and no module, in words for a log, or nothing where one does. */
export function whyNot(): string | undefined {
    return taken.whyNot();
}

/**
 * Why the package's own code checks an ID token and no module, in words for a log, or nothing where
 * one does. A module built with `webhook` and without `webhook-id-token` verifies a delivery and
 * does not check an ID token.
 */
export function whyNotCheckingIdTokens(): string | undefined {
    return checking.whyNot();
}

/**
 * Why the package's own code signs and no module, in words for a log, or nothing where one does. A
 * module built with `webhook` and without `webhook-sign` verifies and does not sign.
 */
export function whyNotSigning(): string | undefined {
    return signing.whyNot();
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
    const asked = taken.module();
    if (asked === undefined) {
        return ownVerify(scheme, delivery);
    }
    // A name that is no vendor is refused as the package's own code refuses it.
    const [under] = row(scheme);
    const body = bytes(delivery.body);
    const secrets: string[] = [];
    const request = {
        ...(typeof scheme === 'string' ? { vendor: scheme } : { scheme: described(scheme) }),
        headers: carried(delivery.headers, secrets),
        // The keys, each handed to the module beside the request and to nothing else.
        keys: delivery.keys.map((key) => ({ secret: lent(exposed(key), secrets), id: key.id })),
        now: told(delivery.clock),
        // Each bound as the package's own code takes it, so the module is handed one it reads.
        tolerance: delivery.tolerance === undefined ? undefined : toleranceOf(delivery.tolerance),
        most_signatures:
            delivery.mostSignatures === undefined ? undefined : mostOf(delivery.mostSignatures),
        method: delivery.sent?.method,
        url: delivery.sent?.url,
    };
    return kept(
        under,
        through(() => asked.verify(JSON.stringify(request), body, secrets)),
    );
}

/**
 * The headers that sign `outgoing` under the vendor `scheme` names or describes with `key`, as
 * that vendor would send them.
 *
 * It is the other side of {@link verify}: whatever this signs, that accepts with the same key, at
 * the same time. Where a vendor sends a signature in two headers, both are written: Forgejo writes
 * Gitea's beside its own. A Twilio key with an id is a shared key, which Twilio signs with
 * HMAC-SHA256 and names in a header of settings. Every header it writes is held to `http`'s rule
 * of a header, so an id, a key's id or a scheme of one's own with a line break is refused.
 *
 * @throws {@link Unsigned}, where the scheme signs nothing, the key does not fit it, the delivery
 * lacks what it signs, or a header it would write cannot be written as one header.
 */
export async function sign(
    scheme: Vendor | Scheme,
    key: SendingKey,
    outgoing: Outgoing,
): Promise<SignedHeaders> {
    const asked = signing.module();
    if (asked === undefined) {
        return ownSign(scheme, key, outgoing);
    }
    // A name that is no vendor is refused as the package's own code refuses it.
    row(scheme);
    const body = bodyOf(outgoing.body);
    const secrets: string[] = [];
    const request = {
        ...(typeof scheme === 'string' ? { vendor: scheme } : { scheme: described(scheme) }),
        // The key to sign with, handed to the module beside the request and to nothing else.
        key:
            key instanceof PrivateKey
                ? { pem: lent(exposed({ secret: key.pem }), secrets), id: key.id }
                : { secret: lent(exposed(key), secrets), id: key.id },
        at: named(outgoing.at),
        id: outgoing.id,
        method: outgoing.sent?.method,
        url: outgoing.sent?.url,
    };
    const written = handed(() => asked.sign(JSON.stringify(request), body, secrets), unsigned);
    return JSON.parse(written) as SignedHeaders;
}

/** The refusal to sign of the package's own code for the module's of `kind`. */
function unsigned(kind: string): Unsigned | undefined {
    return (UNSIGNED_KINDS as readonly string[]).includes(kind)
        ? new Unsigned(kind as UnsignedKind)
        : undefined;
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
    const asked = taken.module();
    if (asked === undefined) {
        return ownToken(delivery);
    }
    const secrets: string[] = [];
    const request = {
        headers: carried(delivery.headers, secrets),
        // Keys that are not there are none, which is what JSON says with `null`.
        jwks: delivery.jwks ?? null,
        audience: delivery.audience,
        email: delivery.email,
        issuers: delivery.issuers,
        now: told(delivery.clock),
    };
    return kept(
        SCHEME,
        through(() => asked.verifyToken(JSON.stringify(request), secrets)),
    );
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
    const asked = checking.module();
    if (asked === undefined) {
        return ownCheck(check);
    }
    const secrets: string[] = [];
    const request = {
        ...stated(check, secrets),
        // Keys that are not there are none, which is what JSON says with `null`.
        jwks: check.jwks ?? null,
    };
    return tokenOf(through(() => asked.checkIdToken(JSON.stringify(request), secrets)));
}

/**
 * The token the Bot Framework sent with the activity `delivery` carries, where one of the keys of
 * its set endorsed for its channel signed it and it says what its cloud's rules for the bot ask: a
 * bearer token of RFC 7519 the cloud's issuer issued for the bot's app id, signed with RS256 alone,
 * its times held give or take five minutes. Its `serviceurl` claim, `SERVICE_URL`, is the
 * service the activity is answered through: the activity names one in its body too, as its
 * `serviceUrl`, and its caller holds the one to the other.
 *
 * The proof is `presented`. Its id is written as every ID token's is, but it is no delivery's id:
 * the Bot Connector sends one token with every activity while it lasts, about an hour, so
 * {@link once} would refuse every activity after the first. One the Connector sends again is told by
 * the activity's own `id`. That refuses no replay: nothing signs the body, so whoever has seen the
 * token writes any `id` they like for as long as it lasts.
 *
 * @throws {@link Refused}, which says why the token is refused, and `TypeError` where the cloud is
 * none.
 */
export async function verifyBotFramework(delivery: BotFrameworkDelivery): Promise<IdToken> {
    const asked = checking.module();
    if (asked === undefined) {
        return ownCheck(botFrameworkCheck(delivery));
    }
    const secrets: string[] = [];
    const request = {
        headers: carried(delivery.headers, secrets),
        // Keys that are not there are none, which is what JSON says with `null`.
        jwks: delivery.jwks ?? null,
        cloud: cloudOf(delivery.cloud),
        app_id: delivery.appId,
        channel: delivery.channel,
        now: told(delivery.clock),
    };
    return tokenOf(through(() => asked.checkBotFramework(JSON.stringify(request), secrets)));
}

/**
 * The keys of the Bot Framework's set `jwks`, as it publishes them, parsed, that are endorsed for
 * the channel `channel`, such as `msteams`, and the ids of those it publishes for other channels
 * alone: a token signed with one of them is `unknown_key` to {@link verifyBotFramework}, as one
 * signed with a key the framework does not publish is, and {@link BotFrameworkEndorsement.passesOver}
 * tells the two apart by the `keyId` {@link screenIdToken} reads.
 *
 * @throws {@link Refused} of kind `unusable_key` where the set is not one.
 */
export function botFrameworkEndorsement(jwks: unknown, channel: string): BotFrameworkEndorsement {
    const asked = checking.module();
    if (asked === undefined) {
        return ownEndorsement(jwks, channel);
    }
    // Keys that are not there are none, which is what JSON says with `null`.
    const written = JSON.stringify(jwks ?? null);
    const named = JSON.parse(through(() => asked.botFrameworkEndorsement(written, channel))) as {
        readonly endorsed: readonly (string | null)[];
        readonly passed_over: readonly string[];
    };
    return new BotFrameworkEndorsement(named.endorsed, named.passed_over);
}

/** The token the module checked, as the package's own {@link IdToken}. */
function tokenOf(checked: Checked): IdToken {
    const said = JSON.parse(checked.said()) as {
        readonly issuer: string;
        readonly subject: string | null;
    };
    const { issuer } = said;
    // A bearer token that names no one is written with a subject of null.
    const subject = said.subject ?? undefined;
    const claim = (name: string) => checked.claim(name) ?? undefined;
    return new IdToken(issuer, subject, claim, kept(SCHEME, checked.verified()));
}

/**
 * The token `screen` presents held to its rules with no key: its form, a critical member of its
 * header, its algorithm, its issuer, its audience and authorized party, and its times. It answers
 * which keys check it, and {@link checkIdToken} then checks the whole token, its signature first.
 *
 * Nothing here is proven. It refuses a token that cannot pass before keys are fetched or a store
 * is read for it, and so it tells whoever presents a token which of these rules it passes, forged
 * or not. It never asks the nonce, which it would tell, how long ago the user signed in, or the
 * claims' patterns.
 *
 * @throws {@link Refused}, in the order `checkIdToken` asks the same, and `TypeError` where its
 * rules cannot be read.
 */
export function screenIdToken(screen: IdTokenScreen): ScreenedIdToken {
    const asked = checking.module();
    if (asked === undefined) {
        return ownScreen(screen);
    }
    const secrets: string[] = [];
    const request = stated(screen, secrets);
    const written = through(() => asked.screenIdToken(JSON.stringify(request), secrets));
    const screened = JSON.parse(written) as {
        readonly issuer: string;
        readonly key_id: string | null;
    };
    // A token that names no key is written with a key of null.
    return { issuer: screened.issuer, keyId: screened.key_id ?? undefined };
}

/**
 * What a check or a screen of `given` hands the module, but the keys: the token, and what it is
 * held to that was issued with it, each added to `secrets` and named by its place. Rules that
 * cannot be read are refused as the package's own code refuses them.
 */
function stated(given: IdTokenScreen, secrets: string[]): object {
    const rules = rulesOf(given);
    const maybe = (value: string | undefined): number | undefined =>
        value === undefined ? undefined : lent(value, secrets);
    return {
        token: lent(given.token.expose(), secrets),
        issuers: rules.issuers,
        audiences: rules.audiences,
        profile: rules.profile,
        party: rules.party,
        nonce: maybe(rules.nonce),
        access_token: maybe(rules.accessToken?.expose()),
        code: maybe(rules.code?.expose()),
        require_hashes: rules.requireHashes,
        algorithms: rules.algorithms.map(nameOf),
        leeway: rules.leeway,
        max_age: rules.maxAge,
        lifetime: rules.lifetime,
        fewest_rsa_bits: rules.fewestRsaBits,
        claims: Object.fromEntries(rules.claims),
        now: told(given.clock),
    };
}

/**
 * The delivery, unless `seen` was told of it before.
 *
 * It is remembered until `until`, and never for less long than its signed time is accepted.
 * For a vendor that signs no time, a captured delivery is refused for exactly as long as it
 * is remembered.
 *
 * A delivery is remembered before it is handled. Where handling fails, {@link release} forgets it,
 * so the vendor's next attempt is accepted; until then, that attempt is refused where its signed
 * id, or all it signs, is the same.
 *
 * @throws {@link Refused} where the delivery was accepted before, where nothing says which
 * delivery it is, and where the store fails: a delivery that may be a replay is not accepted.
 * What a store fails with is the store's to log, because it may name a password.
 * @throws `TypeError` where `until` is no time.
 */
export async function once(
    verified: Verified,
    seen: Pick<Seen, 'insert'>,
    until: Date,
): Promise<Verified> {
    const last = until.getTime();
    if (Number.isNaN(last)) {
        throw new TypeError('a delivery is remembered until a time, and this is none');
    }
    const module = taken.module();
    const handle = handles.get(verified);
    if (module === undefined || handle === undefined) {
        // One the module did not verify is the package's own to accept, as it answers the same.
        return ownOnce(verified, seen, until);
    }
    // Past what the module names, a delivery is remembered as long as it names.
    const latest = new Date(nearest(last)).toISOString();
    // The module keeps nothing of what a store threw, so the package keeps it here, withheld, and
    // says it as its own code does.
    let failed: Refused | undefined;
    const watched: Pick<Seen, 'insert'> = {
        insert: async (id, at) => {
            try {
                return await seen.insert(id, at);
            } catch (error) {
                failed = unkept(error);
                throw error;
            }
        },
    };
    try {
        await module.once(handle, watched, latest);
    } catch (error) {
        throw failed ?? translated(error, refusal);
    }
    return verified;
}

/**
 * Forgets the delivery in `seen`, which {@link once} remembered, so that the vendor's next attempt
 * is accepted: for a delivery whose handling failed before anything it did was kept. One released
 * after that is handled twice. A delivery that names no id was never remembered, and nothing is
 * asked of the store.
 *
 * @throws {@link Refused} of kind `unkept` where the store fails: the delivery may still be
 * remembered, and the vendor's next attempt refused as a replay. What a store fails with is the
 * store's to log, because it may name a password.
 */
export async function release(verified: Verified, seen: Pick<Seen, 'release'>): Promise<void> {
    const module = taken.module();
    const handle = handles.get(verified);
    if (module === undefined || handle === undefined) {
        // One the module did not verify is the package's own to release, as it answers the same.
        return ownRelease(verified, seen);
    }
    // The module keeps nothing of what a store threw, so the package keeps it here, withheld.
    let failed: Refused | undefined;
    const watched: Pick<Seen, 'release'> = {
        release: async (id) => {
            try {
                await seen.release(id);
            } catch (error) {
                failed = unkept(error);
                throw error;
            }
        },
    };
    try {
        await module.release(handle, watched);
    } catch (error) {
        throw failed ?? translated(error, refusal);
    }
}

/** The place of `value` in `secrets`, to which it is added: how a request names a credential. */
function lent(value: string, secrets: string[]): number {
    secrets.push(value);
    return secrets.length - 1;
}

/**
 * `headers` as the module reads them, each `[name, value]`, but an `Authorization` header, whose
 * value is a credential: it is added to `secrets`, and written as the piece that names its place.
 */
function carried(headers: Received, secrets: string[]): unknown[] {
    return Array.from(headers, ([name, value]) =>
        sameAscii(name, 'authorization')
            ? [name, [{ secret: lent(value, secrets) }]]
            : [name, value],
    );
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
    if (scheme.kind === 'body') {
        return {
            kind: scheme.kind,
            header: scheme.header,
            prefix: scheme.prefix,
            hash: scheme.hash,
            encoding: scheme.encoding,
        };
    }
    // A stamped scheme with no label of its own has none in the JSON, as `undefined` is written.
    return scheme.kind === 'stamped'
        ? { kind: scheme.kind, header: scheme.header, label: scheme.label }
        : { kind: scheme.kind, header: scheme.header };
}

/** `at` as the module reads it, and as the package's own code does: see {@link instant}. */
function named(at: Date): string {
    return new Date(instant(at)).toISOString();
}

/**
 * The time `clock` tells, as {@link named} writes it. The module is handed the time with the
 * request, so the clock is read once, as the request is made.
 */
function told(clock: Clock): string {
    return named(clock.now());
}

/** What `handle` proves of a delivery checked under `scheme`, kept beside it for `once`. */
function kept(scheme: string, handle: Handle): Verified {
    const { proof, id, until, key, digest } = JSON.parse(handle.proven()) as {
        readonly proof: Verified['proof'];
        readonly id: string | null;
        readonly until: string | null;
        readonly key: string | null;
        readonly digest: string | null;
    };
    const verified: Verified = {
        scheme,
        proof,
        id,
        until: until === null ? null : new Date(until),
        key,
        digest,
    };
    handles.set(verified, handle);
    return verified;
}

function through<T>(call: () => T): T {
    return handed(call, refusal);
}

/**
 * The refusal of the package's own code for the module's of `kind`, built from its detail: what it
 * is about, as `what`, and which time is not accepted, as `timing`.
 */
function refusal(kind: string, _said: string, detail: Detail): Refused | undefined {
    if (!(KINDS as readonly string[]).includes(kind)) {
        return undefined;
    }
    const timing = TIMING_NAMES.find((one) => one === detail['timing']);
    return new Refused(kind as Kind, detail['what'], timing);
}
