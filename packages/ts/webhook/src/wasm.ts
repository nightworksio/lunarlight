// The public calls, which the wasm module answers where it was given one that matches this package,
// and the package's own code otherwise. The two answer the same.

import { sameAscii } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    type Detail,
    type Exports,
    type RequireWasm,
    type UseWasm,
    type WhyNot,
    handoff,
    through as handed,
} from '@nightworksio/lunarlight-handoff';
import { type IdToken, checkIdToken } from '@nightworksio/lunarlight-openid';
import { type Checked, nearest, tokenOf, writtenAt } from '@nightworksio/lunarlight-openid/token';

import {
    type BotFrameworkDelivery,
    BotFrameworkEndorsement,
    botFrameworkCheck,
    cloudOf,
    endorsement as ownEndorsement,
} from './bot-framework.ts';
import { type Scheme, type Vendor, row } from './catalogue.ts';
import { type Delivery, type Received, exposed, mostOf, toleranceOf } from './delivery.ts';
import { SCHEME, type TokenDelivery, verifyToken as ownToken } from './openid.ts';
import { KINDS, type Kind, Refused, TIMING_NAMES, asDelivery } from './refused.ts';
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
interface Module extends Exports {
    readonly verify: (request: string, body: Uint8Array, secrets: string[]) => Handle;
    readonly verifyToken: (request: string, secrets: string[]) => Handle;
    readonly once: (verified: Handle, until: string) => Question | undefined;
    readonly release: (verified: Handle) => Question | undefined;
}

/** What the module asks the store about. */
interface About {
    readonly id: string;
    /** The instant an id is kept until, in RFC 3339, of a question that inserts one. */
    readonly until: string;
}

/**
 * What the module asks of the store before it is done with a delivery, an {@link About} as JSON, and
 * how it goes on once it is answered. The module makes no promise of its own, which would never
 * settle if it broke off.
 */
interface Question {
    asks(): string;
    answer(answer: string): Question | undefined;
}

/**
 * What this package asks of a module that checks the Bot Framework's token, which it answers as
 * openid's ID token, and sorts its key set. The check is a part of the engine a build may leave
 * out, `webhook-id-token`, so that a Worker that verifies vendors' deliveries carries no rules and
 * no claim patterns.
 */
interface IdTokens extends Exports {
    readonly checkBotFramework: (request: string, secrets: string[]) => Checked;
    readonly botFrameworkEndorsement: (jwks: string, channel: string) => string;
}

/**
 * What this package asks of a module that signs. Signing is a part of the engine a build may leave
 * out, `webhook-sign`, so that a Worker that only verifies carries no signer.
 */
interface Signing extends Exports {
    readonly sign: (request: string, body: Uint8Array, secrets: string[]) => string;
}

/** A delivery the module verified, which it alone can accept once. */
interface Handle {
    proven(): string;
}

const taken = handoff<Module>('webhook', VERSION, ['verify', 'verifyToken', 'once', 'release']);

/**
 * The module that checks the Bot Framework's token, which a module that verifies may not be: see
 * {@link IdTokens}.
 */
const checking = handoff<IdTokens>('webhook-id-token', VERSION, [
    'checkBotFramework',
    'botFrameworkEndorsement',
]);

/** The module that signs, which a module that verifies may not be: see {@link Signing}. */
const signing = handoff<Signing>('webhook-sign', VERSION, ['sign']);

/**
 * The module's delivery behind each one it verified, and that module, which `once` hands it back to:
 * another start of the module knows nothing of it.
 */
const handles = new WeakMap<Verified, { readonly asked: Module; readonly handle: Handle }>();

/**
 * Makes {@link verify}, {@link verifyToken} and {@link once} use the wasm module from now on, where it
 * carries the verifier at this package's version, and answers whether they do.
 * {@link verifyBotFramework} and {@link botFrameworkEndorsement} use it too where it carries the
 * check of the Bot Framework's token, and {@link sign} where it carries the signer, each of which a
 * build may leave out: {@link whyNotCheckingIdTokens} and {@link whyNotSigning} say why they do not.
 * An ID token is checked by the openid package, which is given the module of its own.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('@nightworksio/lunarlight-wasm')`. A module that is missing, not started, built without the
 * verifier, of another version or broken off is refused, and the package's own code is used, which answers the
 * same: {@link whyNot} says which of those it was. The call made last decides, whichever settles
 * first, and one that is refused puts the package's own code back.
 *
 * With `required`, it is {@link requireWasm}.
 */
export const useWasm: UseWasm = async (given, options) => {
    if (options?.required === true) {
        await requireWasm(given);
        return true;
    }
    const [verifies] = await Promise.all([
        taken.useWasm(given),
        checking.useWasm(given),
        signing.useWasm(given),
    ]);
    return verifies;
};

/**
 * Takes `given` as {@link useWasm} does, and from now on requires a module, so that the package's own
 * code never answers in the module's place, for as long as the package is loaded, whatever is given
 * after.
 *
 * It rejects with a `ModuleRequired` where the verifier is refused. The check of the Bot Framework's
 * token and the signer are required too, and a build may leave them out: where the module carries
 * none, it is not refused for that, and {@link verifyBotFramework},
 * {@link botFrameworkEndorsement} or {@link sign} throws a `ModuleRequired` when called, which
 * {@link whyNotCheckingIdTokens} and {@link whyNotSigning} say beforehand.
 */
export const requireWasm: RequireWasm = async (given) => {
    await Promise.all([
        taken.requireWasm(given),
        // What a build may leave out throws where it is called, and not here.
        checking.requireWasm(given).catch(() => undefined),
        signing.requireWasm(given).catch(() => undefined),
    ]);
};

/** Why no module answers, in words for a log, or nothing where one does. */
export const whyNot: WhyNot = taken.whyNot;

/**
 * Why no module checks the Bot Framework's token, in words for a log, or
 * nothing where one does. A module built with `webhook` and without `webhook-id-token` verifies a
 * delivery and does not check that token.
 */
export const whyNotCheckingIdTokens: WhyNot = checking.whyNot;

/**
 * Why no module signs, in words for a log, or nothing where one does. A
 * module built with `webhook` and without `webhook-sign` verifies and does not sign.
 */
export const whyNotSigning: WhyNot = signing.whyNot;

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
        asked,
        under,
        through(asked, () => asked.verify(JSON.stringify(request), body, secrets)),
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
        at: writtenAt(outgoing.at),
        id: outgoing.id,
        method: outgoing.sent?.method,
        url: outgoing.sent?.url,
    };
    const written = handed(
        asked,
        () => asked.sign(JSON.stringify(request), body, secrets),
        unsigned,
    );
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
        asked,
        SCHEME,
        through(asked, () => asked.verifyToken(JSON.stringify(request), secrets)),
    );
}

/**
 * The token the Bot Framework sent with the activity `delivery` carries, where one of the keys of
 * its set endorsed for its channel signed it and it says what its cloud's rules for the bot ask: a
 * bearer token of RFC 7519 the cloud's issuer issued for the bot's app id, signed with RS256 alone,
 * its times held give or take five minutes. Its `serviceurl` claim, `SERVICE_URL`, is the
 * service the activity is answered through: the activity names one in its body too, as its
 * `serviceUrl`, and its caller holds the one to the other.
 *
 * It is the openid package's ID token, held to rules of that package. Its id is written as every
 * ID token's is, but it is no delivery's id: the Bot Connector sends one token with every activity
 * while it lasts, about an hour, so taking it once, as {@link once} takes a delivery, would refuse
 * every activity after the first. One the Connector sends again is told by the activity's own `id`.
 * That refuses no replay: nothing signs the body, so whoever has seen the token writes any `id` they
 * like for as long as it lasts.
 *
 * @throws {@link Refused}, which says why the token is refused as a delivery's, and `TypeError`
 * where the cloud is none.
 */
export async function verifyBotFramework(delivery: BotFrameworkDelivery): Promise<IdToken> {
    const asked = checking.module();
    if (asked === undefined) {
        // The package's own code holds it to openid's rules, whose refusals are the delivery's.
        return checkIdToken(botFrameworkCheck(delivery)).catch((error: unknown) => {
            throw asDelivery(error);
        });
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
    return tokenOf(
        asked,
        through(asked, () => asked.checkBotFramework(JSON.stringify(request), secrets)),
    );
}

/**
 * The keys of the Bot Framework's set `jwks`, as it publishes them, parsed, that are endorsed for
 * the channel `channel`, such as `msteams`, and the ids of those it publishes for other channels
 * alone: a token signed with one of them is `unknown_key` to {@link verifyBotFramework}, as one
 * signed with a key the framework does not publish is, and {@link BotFrameworkEndorsement.passesOver}
 * tells the two apart by the `keyId` the openid package's `screenIdToken` reads.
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
    const named = JSON.parse(
        through(asked, () => asked.botFrameworkEndorsement(written, channel)),
    ) as {
        readonly endorsed: readonly (string | null)[];
        readonly passed_over: readonly string[];
    };
    return new BotFrameworkEndorsement(named.endorsed, named.passed_over);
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
    const held = handles.get(verified);
    if (taken.module() === undefined || held === undefined) {
        // One the module did not verify is the package's own to accept, as it answers the same.
        return ownOnce(verified, seen, until);
    }
    // Past what the module names, a delivery is remembered as long as it names.
    const latest = new Date(nearest(last)).toISOString();
    const { asked, handle } = held;
    await answered(
        asked,
        () => asked.once(handle, latest),
        async ({ id, until: at }) => {
            // Only a store that says a delivery is new makes it one, whatever else it answers.
            const fresh: unknown = await seen.insert(id, new Date(at));
            return fresh === true;
        },
    );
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
    const held = handles.get(verified);
    if (taken.module() === undefined || held === undefined) {
        // One the module did not verify is the package's own to release, as it answers the same.
        return ownRelease(verified, seen);
    }
    const { asked, handle } = held;
    await answered(
        asked,
        () => asked.release(handle),
        async ({ id }) => {
            await seen.release(id);
            return null;
        },
    );
}

/**
 * Puts each question the module asks, from the one `begun` answers, to `store`, and hands its answer
 * back until the module is done.
 *
 * The module is told that a store failed and nothing of why, so what the store threw is kept here,
 * withheld, and said as the package's own code says it. A module that breaks off, in this or in
 * another call while the store is waited for, is a fault at the next step.
 */
async function answered(
    asked: Module,
    begun: () => Question | undefined,
    store: (about: About) => Promise<boolean | null>,
): Promise<void> {
    let question = through(asked, begun);
    while (question !== undefined) {
        const waiting = question;
        const about = JSON.parse(through(asked, () => waiting.asks())) as About;
        let failed: Refused | undefined;
        const answer = await store(about).then(
            (ok) => ({ ok }),
            (error: unknown) => {
                failed = unkept(error);
                return { error: 'unkept' };
            },
        );
        try {
            question = through(asked, () => waiting.answer(JSON.stringify(answer)));
        } catch (error) {
            throw failed ?? error;
        }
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

/**
 * The time `clock` tells, as openid's `writtenAt` writes it for the module. The module is handed
 * the time with the request, so the clock is read once, as the request is made.
 */
function told(clock: Clock): string {
    return writtenAt(clock.now());
}

/** What `handle`, which `asked` gave, proves of a delivery checked under `scheme`, kept for `once`. */
function kept(asked: Module, scheme: string, handle: Handle): Verified {
    const { proof, id, until, key, digest } = JSON.parse(through(asked, () => handle.proven())) as {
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
    handles.set(verified, { asked, handle });
    return verified;
}

/** What `call` asks of `asked`, or the package's own refusal for what the module threw. */
function through<T>(asked: Exports, call: () => T): T {
    return handed(asked, call, refusal);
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
