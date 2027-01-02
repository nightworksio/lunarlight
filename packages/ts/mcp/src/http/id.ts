// What names a session over HTTP, and what names an event of a stream.

import { HOST_RANDOM, type Random } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import { Secret, SecretText, inspectedAsRedacted } from '@nightworksio/lunarlight-secret';

import { McpError } from '../error.ts';
import { MOST_COUNTED, counted } from '../wire.ts';

/** The most bytes a session id a client presents may be. */
export const MOST_SESSION_ID = 128;

/** How many random bytes a session id is drawn from. */
const DRAWN = 32;

/** The most a stream's number may be: what 32 bits hold. */
export const MOST_STREAM = 0xff_ff_ff_ff;

/**
 * What names a session over HTTP. Whoever holds it speaks for the session, so it is a secret: its
 * string, its JSON and what Node's inspector prints are a redaction, and two are compared in the
 * same time wherever they differ.
 */
export class SessionId {
    readonly #id: Secret;

    private constructor(id: Secret) {
        this.#id = id;
    }

    /**
     * A new id: 32 bytes of `random`, the host's own source where none is given, in hexadecimal.
     *
     * @throws {McpError} `unrandom` where `random` gave no bytes, since an id that can be guessed
     * names a session to anyone
     */
    static draw(random: Random = HOST_RANDOM): SessionId {
        const bytes = new Uint8Array(DRAWN);
        try {
            random(bytes);
        } catch {
            throw new McpError('unrandom');
        }
        return new SessionId(Secret.of(hex(bytes)));
    }

    /**
     * The id `text` writes, as a client presents it: one to {@link MOST_SESSION_ID} visible ASCII
     * characters, as the protocol has an id.
     *
     * @throws {McpError} `bad_session` where it is anything else
     */
    static read(text: string): SessionId {
        if (text === '' || text.length > MOST_SESSION_ID || /[^!-~]/.test(text)) {
            throw new McpError('bad_session');
        }
        return new SessionId(Secret.of(text));
    }

    /**
     * The id itself, to key what the application keeps of the session, and for nothing that is
     * printed.
     */
    expose(): string {
        return this.#id.expose();
    }

    /** Whether `other` is the same id, compared in the same time wherever the two differ. */
    sameAs(other: SessionId): boolean {
        return this.#id.sameAs(other.#id);
    }

    /**
     * The id as a header's value, which redacts it wherever the header is printed.
     *
     * @internal
     */
    header(): SecretText {
        return SecretText.of(this.#id);
    }

    /** A redaction, as a secret shows itself. */
    redacted(): string {
        return this.#id.redacted();
    }

    /** A redaction. */
    toString(): string {
        return this.redacted();
    }

    /** A redaction. */
    toJSON(): string {
        return this.redacted();
    }
}

inspectedAsRedacted(SessionId);

/**
 * What names an event of a stream: the stream's number and the event's place in it, written
 * `stream-sequence`.
 *
 * The protocol has an id name its stream, so a client that resumes is sent the events of the stream
 * it lost and of no other.
 */
export class EventId {
    /** The number of the stream the event is of. */
    readonly stream: number;
    /** The event's place in its stream, counted from one. */
    readonly sequence: number;

    /** @internal */
    constructor(stream: number, sequence: number) {
        this.stream = stream;
        this.sequence = sequence;
    }

    /**
     * The id `text` writes, as a client hands back the last it saw.
     *
     * @throws {McpError} `bad_event_id` where it is not two whole numbers with a `-` between them,
     * each written the one way and no larger than a stream's
     */
    static read(text: string): EventId {
        const dash = text.indexOf('-');
        const stream = dash === -1 ? undefined : counted(text.slice(0, dash), MOST_STREAM);
        const sequence = counted(text.slice(dash + 1), MOST_COUNTED);
        if (stream === undefined || sequence === undefined) {
            throw new McpError('bad_event_id');
        }
        return new EventId(stream, sequence);
    }

    /** The id as it is written: `stream-sequence`. */
    toString(): string {
        return `${this.stream}-${this.sequence}`;
    }
}
