import { type BotFrameworkDelivery, BotFrameworkEndorsement } from './bot-framework.ts';
import { type Scheme, type Vendor } from './catalogue.ts';
import { type Delivery } from './delivery.ts';
import { IdToken, type IdTokenCheck, type IdTokenScreen, type ScreenedIdToken } from './id-token.ts';
import { type TokenDelivery } from './openid.ts';
import { type Outgoing, type SendingKey, type SignedHeaders } from './sign.ts';
import { type Seen, type Verified } from './verified.ts';
/**
 * The version of this package. A module is used only where it carries the verifier at this version,
 * since one of another version may answer otherwise.
 */
export declare const VERSION = "0.0.0";
/**
 * Makes {@link verify}, {@link verifyToken} and {@link once} use the wasm module from now on, where it
 * carries the verifier at this package's version, and answers whether they do. {@link checkIdToken}
 * and {@link screenIdToken} use it too where it carries the check of an ID token, and {@link sign}
 * where it carries the signer, each of which a build may leave out: {@link whyNotCheckingIdTokens}
 * and {@link whyNotSigning} say why they do not.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('../../wasm/src/index.ts')`. A module that is missing, not started, built without the
 * verifier or of another version is refused, and the package's own code is used, which answers the
 * same: {@link whyNot} says which of those it was. The call made last decides, whichever settles
 * first, and one that is refused puts the package's own code back.
 *
 * With `required`, it is {@link requireWasm}.
 */
export declare function useWasm(given: unknown, options?: {
    readonly required?: boolean;
}): Promise<boolean>;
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
export declare function requireWasm(given: unknown): Promise<void>;
/** Why the package's own code answers and no module, in words for a log, or nothing where one does. */
export declare function whyNot(): string | undefined;
/**
 * Why the package's own code checks an ID token and no module, in words for a log, or nothing where
 * one does. A module built with `webhook` and without `webhook-id-token` verifies a delivery and
 * does not check an ID token.
 */
export declare function whyNotCheckingIdTokens(): string | undefined;
/**
 * Why the package's own code signs and no module, in words for a log, or nothing where one does. A
 * module built with `webhook` and without `webhook-sign` verifies and does not sign.
 */
export declare function whyNotSigning(): string | undefined;
/**
 * Verifies that `delivery` is from the vendor `scheme` names or describes.
 *
 * What was proven is in the answer, and it is not the same for every vendor: see
 * {@link Verified}.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export declare function verify(scheme: Vendor | Scheme, delivery: Delivery): Promise<Verified>;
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
export declare function sign(scheme: Vendor | Scheme, key: SendingKey, outgoing: Outgoing): Promise<SignedHeaders>;
/**
 * Verifies that the token a delivery carries is the expected one, signed by its issuer.
 *
 * The token says who sent the delivery and nothing of its body, so the proof is `presented`,
 * and the same token comes with many deliveries. A message is known by the id in its body.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export declare function verifyToken(delivery: TokenDelivery): Promise<Verified>;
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
export declare function checkIdToken(check: IdTokenCheck): Promise<IdToken>;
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
 * {@link once} would refuse every activity after the first. A replay is told by the activity's own
 * `id`, which its body names.
 *
 * @throws {@link Refused}, which says why the token is refused, and `TypeError` where the cloud is
 * none.
 */
export declare function verifyBotFramework(delivery: BotFrameworkDelivery): Promise<IdToken>;
/**
 * The keys of the Bot Framework's set `jwks`, as it publishes them, parsed, that are endorsed for
 * the channel `channel`, such as `msteams`, and the ids of those it publishes for other channels
 * alone: a token signed with one of them is `unknown_key` to {@link verifyBotFramework}, as one
 * signed with a key the framework does not publish is, and {@link BotFrameworkEndorsement.passesOver}
 * tells the two apart by the `keyId` {@link screenIdToken} reads.
 *
 * @throws {@link Refused} of kind `unusable_key` where the set is not one.
 */
export declare function botFrameworkEndorsement(jwks: unknown, channel: string): BotFrameworkEndorsement;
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
export declare function screenIdToken(screen: IdTokenScreen): ScreenedIdToken;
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
export declare function once(verified: Verified, seen: Pick<Seen, 'insert'>, until: Date): Promise<Verified>;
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
export declare function release(verified: Verified, seen: Pick<Seen, 'release'>): Promise<void>;
