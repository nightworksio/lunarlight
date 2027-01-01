/**
 * Verifying that a webhook came from who it says.
 *
 * Every vendor signs its deliveries a little differently, and an integration that carries its
 * own verifier has its own mistakes to make: a comparison that is not constant-time, a
 * timestamp nobody checks, a replay nobody notices. Here a vendor is a row in a catalogue, and
 * one verifier reads the row. A refusal says why, and never which byte was wrong.
 *
 * {@link verifyBotFramework} checks the token Microsoft's Bot Framework sends with what a channel
 * posts to a bot, under the framework's rules, with the keys of its set endorsed for the channel,
 * and {@link botFrameworkEndorsement} names those keys and the ids of the others, so a caller tells a
 * key the framework does not publish from one it publishes for other channels alone. Those rules
 * are the openid package's, which checks any ID token, and {@link verifiedToken} makes a token it
 * checked the delivery {@link once} takes once.
 *
 * {@link verify} takes a caller's own tolerance of a signed time and bound on the signatures a
 * delivery carries, within {@link MOST_TOLERANCE} and {@link MOST_SIGNATURES}, and {@link release}
 * forgets a delivery {@link once} accepted whose handling failed, so its sender's next attempt is
 * accepted.
 *
 * What comes out is plain data, and nothing here fetches a key or asks the host for the time: a
 * check reads the time through the `Clock` of `@nightworksio/lunarlight-clock` it is handed. The Rust crate and the PHP extension answer the
 * same cases, in `vectors/webhook/`.
 *
 * The engine is the Rust crate's, built as the wasm module, wherever {@link useWasm} is given one: the
 * package's own code, on WebCrypto, is for a host that cannot afford the module, and answers the same.
 */

export {
    BOT_FRAMEWORK_CLOUDS,
    BOT_FRAMEWORK_LEEWAY,
    type BotFrameworkCloud,
    type BotFrameworkDelivery,
    BotFrameworkEndorsement,
    type BotFrameworkRow,
    SERVICE_URL,
} from './bot-framework.ts';
export { type Scheme, type Vendor, vendors } from './catalogue.ts';
export {
    type Delivery,
    type Key,
    MOST_SIGNATURES,
    MOST_TOLERANCE,
    type Received,
    type Sent,
} from './delivery.ts';
export { type TokenDelivery, verifiedToken } from './openid.ts';
export { type Kind, Refused, type Timing } from './refused.ts';
export {
    type Outgoing,
    PrivateKey,
    type SendingKey,
    type SignedHeaders,
    type UnsignedKind,
    Unsigned,
} from './sign.ts';
export type { Seen, Verified } from './verified.ts';
export {
    VERSION,
    botFrameworkEndorsement,
    once,
    release,
    sign,
    requireWasm,
    useWasm,
    verify,
    verifyBotFramework,
    verifyToken,
    whyNot,
    whyNotCheckingIdTokens,
    whyNotSigning,
} from './wasm.ts';
export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
