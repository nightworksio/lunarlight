/**
 * ActivityPub's documents and deliveries, read and checked as a stranger's, as the Rust crate
 * `lunarlight-activitypub` reads and checks them.
 *
 * A server that federates reads what any other server writes, and sends what it writes to any
 * other: an actor's document, a key, an activity, a WebFinger answer and a NodeInfo document are
 * each a stranger's word, so each is read within bounds and taken only as far as it holds of
 * itself. A delivery to an inbox is taken as its sender's only once its signature is the key's of
 * an actor whose own document lists that key, and its activity names that actor.
 *
 * Nothing here sends a request or reads a clock. A request is made to be sent through whatever
 * client the caller holds, one that reaches only public addresses, and the time is handed in. The
 * Rust crate answers the same cases, in `vectors/activitypub/`.
 *
 * - {@link Ids}: what an id may be, and the origin it is on.
 * - {@link Actor}, {@link key}: an actor's document, and the key a signature names;
 *   {@link Owned.kept}, a key the caller keeps from an earlier delivery and vouches for.
 * - {@link Activity}: an activity, read for who sent it and what it is about.
 * - {@link Inbox}: a delivery, checked before and after its key is fetched, signed by RFC 9421 or
 *   by the draft it came of; {@link message}, RFC 9421's signatures, read and written.
 * - {@link outbox}: an activity delivered as a signed request, and the inbox's answer read.
 * - {@link fetching}, {@link answered}: a document fetched by its id.
 * - {@link webfinger} and {@link nodeinfo}: an account asked about, and a server described.
 * - {@link media}: the media types and names documents are served and written with.
 */

export { Activity, ActivityObject } from './activity.ts';
export { ACTOR_TYPES, Actor, ActorKey, Claimed, type Found, Owned, key } from './actor.ts';
export { BOUNDS, type Bounds, Presented } from './cavage.ts';
export { ActivityPubError, type Reason } from './error.ts';
export { answered, fetching } from './fetch.ts';
export { Ids, documentOf } from './id.ts';
export { COVERED, type Delivery, Inbox, MOST_DIGEST, Signed, Verified } from './inbox.ts';
export { type KeyKind, PublicKey, type Signing, signing, signingJwk } from './keys.ts';
export * as media from './media.ts';
export * as message from './message.ts';
export * as nodeinfo from './nodeinfo.ts';
export * as outbox from './outbox.ts';
export {
    type Body,
    BYTES,
    type Context,
    DEPTH,
    Limits,
    MOST_COUNT,
    type Rules,
    rules,
} from './read.ts';
export type { Headers, HttpRequest, HttpResponse } from '@nightworksio/lunarlight-http';
export * as webfinger from './webfinger.ts';
