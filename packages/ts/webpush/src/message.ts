// What is pushed, and how the push service is asked to hold it.

import { MOST_TOPIC_CHARS } from './bounds.ts';
import { WebPushError } from './error.ts';

/**
 * How soon a push service delivers a message (RFC 8030, section 5.3), by the name the `Urgency`
 * header writes: a device that saves its battery takes a message of low urgency later. `normal`
 * is what a push service takes where none is said.
 */
export type Urgency = 'very-low' | 'low' | 'normal' | 'high';

/** Every urgency, from the lowest. */
export const URGENCIES: readonly Urgency[] = ['very-low', 'low', 'normal', 'high'];

/** A topic: 1 to 32 characters of base64url's alphabet. */
const TOPIC = new RegExp(`^[A-Za-z0-9_-]{1,${MOST_TOPIC_CHARS}}$`);

/**
 * A name a message is sent under (RFC 8030, section 5.4): a push service holds one message of a
 * topic for a browser that is away, and a newer one replaces it.
 */
export class Topic {
    readonly #text: string;

    private constructor(text: string) {
        this.#text = text;
    }

    /**
     * The topic `text`: 1 to {@link MOST_TOPIC_CHARS} characters of base64url's alphabet, which is
     * what RFC 8030 has a push service take; one answers 400 to any other. It throws a
     * {@link WebPushError} of `topic` where it is not one.
     */
    static of(text: string): Topic {
        if (!TOPIC.test(text)) {
            throw new WebPushError('topic');
        }
        return new Topic(text);
    }

    /** The topic as it was given. */
    text(): string {
        return this.#text;
    }
}

/**
 * What is pushed: a payload, or none to wake the service worker alone, how long the push service
 * keeps it for a browser that is away, in seconds, its {@link Urgency}, the {@link Topic} that
 * replaces a message waiting under the same one, and padding that hides its length.
 *
 * Its JSON shows the payload by its length alone, since what a caller sends is its own.
 */
export class Message {
    readonly #payload: Uint8Array | undefined;
    readonly #ttl: number;
    readonly #urgency: Urgency;
    readonly #topic: Topic | undefined;
    readonly #padding: number;

    private constructor(
        payload: Uint8Array | undefined,
        ttl: number,
        urgency: Urgency = 'normal',
        topic?: Topic,
        padding = 0,
    ) {
        this.#payload = payload;
        this.#ttl = ttl;
        this.#urgency = urgency;
        this.#topic = topic;
        this.#padding = padding;
    }

    /** The message `payload`, kept `ttl` seconds. */
    static of(payload: Uint8Array, ttl: number): Message {
        return new Message(payload, ttl);
    }

    /** A message without a payload, kept `ttl` seconds: it wakes the service worker, and carries no body. */
    static wake(ttl: number): Message {
        return new Message(undefined, ttl);
    }

    /** The same message at `urgency`. */
    withUrgency(urgency: Urgency): Message {
        return new Message(this.#payload, this.#ttl, urgency, this.#topic, this.#padding);
    }

    /** The same message under `topic`. */
    withTopic(topic: Topic): Message {
        return new Message(this.#payload, this.#ttl, this.#urgency, topic, this.#padding);
    }

    /** The same message with `padding` zero bytes after its payload, so its length says less. */
    padded(padding: number): Message {
        return new Message(this.#payload, this.#ttl, this.#urgency, this.#topic, padding);
    }

    /** What is pushed, where there is a payload. */
    payload(): Uint8Array | undefined {
        return this.#payload;
    }

    /**
     * How long the push service keeps it, in seconds, as it was given; it is sent in whole
     * seconds, as the Rust crate counts a `Duration`.
     */
    ttl(): number {
        return this.#ttl;
    }

    urgency(): Urgency {
        return this.#urgency;
    }

    topic(): Topic | undefined {
        return this.#topic;
    }

    /** How many zero bytes are sealed after the payload. */
    padding(): number {
        return this.#padding;
    }

    /** How it is to be held, and the payload by its length alone. */
    toJSON(): {
        readonly payload: number | null;
        readonly ttl: number;
        readonly urgency: Urgency;
        readonly topic: string | null;
        readonly padding: number;
    } {
        return {
            payload: this.#payload?.length ?? null,
            ttl: this.#ttl,
            urgency: this.#urgency,
            topic: this.#topic?.text() ?? null,
            padding: this.#padding,
        };
    }
}
