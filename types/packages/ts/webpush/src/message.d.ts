/**
 * How soon a push service delivers a message (RFC 8030, section 5.3), by the name the `Urgency`
 * header writes: a device that saves its battery takes a message of low urgency later. `normal`
 * is what a push service takes where none is said.
 */
export type Urgency = 'very-low' | 'low' | 'normal' | 'high';
/** Every urgency, from the lowest. */
export declare const URGENCIES: readonly Urgency[];
/**
 * A name a message is sent under (RFC 8030, section 5.4): a push service holds one message of a
 * topic for a browser that is away, and a newer one replaces it.
 */
export declare class Topic {
    #private;
    private constructor();
    /**
     * The topic `text`: 1 to {@link MOST_TOPIC_CHARS} characters of base64url's alphabet, which is
     * what RFC 8030 has a push service take; one answers 400 to any other. It throws a
     * {@link WebPushError} of `topic` where it is not one.
     */
    static of(text: string): Topic;
    /** The topic as it was given. */
    text(): string;
}
/**
 * What is pushed: a payload, or none to wake the service worker alone, how long the push service
 * keeps it for a browser that is away, in seconds, its {@link Urgency}, the {@link Topic} that
 * replaces a message waiting under the same one, and padding that hides its length.
 *
 * Its JSON shows the payload by its length alone, since what a caller sends is its own.
 */
export declare class Message {
    #private;
    private constructor();
    /** The message `payload`, kept `ttl` seconds. */
    static of(payload: Uint8Array, ttl: number): Message;
    /** A message without a payload, kept `ttl` seconds: it wakes the service worker, and carries no body. */
    static wake(ttl: number): Message;
    /** The same message at `urgency`. */
    withUrgency(urgency: Urgency): Message;
    /** The same message under `topic`. */
    withTopic(topic: Topic): Message;
    /** The same message with `padding` zero bytes after its payload, so its length says less. */
    padded(padding: number): Message;
    /** What is pushed, where there is a payload. */
    payload(): Uint8Array | undefined;
    /**
     * How long the push service keeps it, in seconds, as it was given; it is sent in whole
     * seconds, as the Rust crate counts a `Duration`.
     */
    ttl(): number;
    urgency(): Urgency;
    topic(): Topic | undefined;
    /** How many zero bytes are sealed after the payload. */
    padding(): number;
    /** How it is to be held, and the payload by its length alone. */
    toJSON(): {
        readonly payload: number | null;
        readonly ttl: number;
        readonly urgency: Urgency;
        readonly topic: string | null;
        readonly padding: number;
    };
}
