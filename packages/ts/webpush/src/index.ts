/**
 * A Web Push message as the whole request a push service takes, and the push service's answer
 * read, as the Rust crate `lunarlight-webpush` writes and reads them: the same requests, the same
 * answers and the same refusals by the same names.
 *
 * - {@link Sender.request} writes one `POST` to a {@link Subscription}'s endpoint for a
 *   {@link Message}: the payload sealed in RFC 8291's `aes128gcm` with its `Content-Encoding`,
 *   `TTL`, `Urgency`, a {@link Topic} where one is asked (RFC 8030), and the VAPID `Authorization`
 *   of RFC 8292 for the endpoint's origin, counted from the caller's clock. Nothing is sent.
 * - An {@link Endpoint} is a URL from a stranger, read within {@link MOST_ENDPOINT_BYTES} and over
 *   `https` only; {@link Endpoint.service} says which of {@link PUSH_SERVICES}, the push services
 *   browsers subscribe through, it is at, and {@link Subscription.known} refuses one at none.
 * - {@link Answer.read} names the push service's answer: `created`, `gone`, `too_large`,
 *   `rate_limited`, `unauthorized` or `other`, with its `Retry-After`.
 * - Each refusal is a {@link WebPushError} whose kind is the same in every language.
 */

export { ANSWER_KINDS, Answer, type AnswerKind } from './answer.ts';
export {
    MOST_ANSWER_BYTES,
    MOST_ENDPOINT_BYTES,
    MOST_SUBSCRIPTION_BYTES,
    MOST_TOPIC_CHARS,
    MOST_TTL,
} from './bounds.ts';
export { Endpoint } from './endpoint.ts';
export { KINDS, type Kind, WebPushError, says } from './error.ts';
export { Message, Topic, URGENCIES, type Urgency } from './message.ts';
export { type Options, type Seal, Sender } from './send.ts';
export { PUSH_SERVICES, type PushService } from './service.ts';
export { Subscription } from './subscription.ts';
