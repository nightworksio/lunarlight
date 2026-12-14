// The opcodes, the waits and the close codes of Discord's gateway that a session keeps to, apart
// from the session so that the tests hold them to the Rust crate's without making them its API.

/** An event Discord dispatches. */
export const DISPATCH = 0;
/** A beat, sent by either side. */
export const HEARTBEAT = 1;
/** The bot naming itself. */
export const IDENTIFY = 2;
/** A session taken up again. */
export const RESUME = 6;
/** Discord asking the session to reconnect. */
export const RECONNECT = 7;
/** Discord refusing the session. */
export const INVALID_SESSION = 9;
/** Discord greeting the connection with how often to beat. */
export const HELLO = 10;
/** Discord acknowledging a beat. */
export const HEARTBEAT_ACK = 11;

/** The most frames a connection may send in {@link RATE_WINDOW}, Discord's rate limit. */
export const MOST_SENT = 120;
/** The window {@link MOST_SENT} is counted over, in milliseconds. */
export const RATE_WINDOW = 60_000;

/** How often to beat where Discord's greeting names no interval it can be. */
export const BEAT = 41_250;
/**
 * The shortest interval a session beats at, whatever Discord's greeting names: a greeting that asks
 * for a beat each millisecond would otherwise have the session spend its rate limit on beats alone.
 */
export const SHORTEST_BEAT = 1000;
/** The shortest wait before identifying afresh after Discord refused a session; it asks for one to five seconds. */
export const AFRESH_FROM = 1000;
/** How far the wait before identifying afresh is spread past the shortest. */
export const AFRESH_SPREAD = 4000;
/**
 * The close codes after which reconnecting cannot help: the token was refused, the shard or the API
 * version is wrong, or the intents are not allowed.
 */
export const FATAL: ReadonlySet<number> = new Set([4004, 4010, 4011, 4012, 4013, 4014]);
/** The close codes after which the session cannot be taken up again: a wrong sequence, or a timeout. */
export const UNRESUMABLE: ReadonlySet<number> = new Set([4007, 4009]);
