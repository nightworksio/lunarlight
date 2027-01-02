// A WebSocket's frames, read and written as RFC 6455 has them, by a client or by a server, and with
// no connection of their own, as the Rust crate's `frame` reads and writes them.
//
// The two sides differ in one thing alone: a client masks every frame it sends with a key drawn
// afresh for it, and a server masks none, so that a page's script cannot write bytes a proxy between
// them reads as a request of its own (RFC 6455 §10.3).

import { append, joined, lossy, textOf } from '@nightworksio/lunarlight-shared';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import { MESSAGE } from './handshake.ts';
import * as messages from './messages.ts';

/** The most bytes of a control frame's payload (RFC 6455 §5.5): a close, a ping and a pong carry no more. */
export const MOST_CONTROL_BYTES = 125;

/** What a frame is, by the name it has in every language. */
export type Opcode = 'text' | 'binary' | 'close' | 'ping' | 'pong';

/** The number of each opcode a frame carries. */
const NUMBERS: Readonly<Record<Opcode, number>> = {
    text: 0x1,
    binary: 0x2,
    close: 0x8,
    ping: 0x9,
    pong: 0xa,
};

/** A frame that ends a message. */
const FIN = 0x80;

/** The bits RFC 6455 keeps for extensions, of which none is agreed. */
const RESERVED = 0x70;

/** The bit that says a frame is masked. */
const MASKED = 0x80;

/** The opcode of a frame that goes on with a message begun before it. */
const CONTINUATION = 0x0;

/** The opcode numbered `bits`, where a frame may carry it. */
function opcodeOf(bits: number): Opcode | undefined {
    return (Object.keys(NUMBERS) as Opcode[]).find((opcode) => NUMBERS[opcode] === bits);
}

/** Whether it is a control frame: one that is never cut into fragments and may come between a message's. */
function controls(opcode: Opcode | 'continuation'): boolean {
    return opcode === 'close' || opcode === 'ping' || opcode === 'pong';
}

/**
 * Whether `code` is one a close may carry: one RFC 6455 or IANA's registry gives a meaning, or one
 * kept for libraries (3000 to 3999) or for applications (4000 to 4999). `1005`, `1006` and `1015`
 * say what happened to a connection and are never sent.
 */
export function sendable(code: number): boolean {
    return (
        (code >= 1000 && code <= 1003) ||
        (code >= 1007 && code <= 1014) ||
        (code >= 3000 && code <= 4999)
    );
}

/** The payload of a close with `code`: the code, where a close may carry it, and nothing otherwise. */
export function closing(code: number): Uint8Array<ArrayBuffer> {
    return sendable(code) ? Uint8Array.of(code >> 8, code & 0xff) : new Uint8Array(0);
}

/**
 * `payload` as one whole frame a client sends: masked with `key` (RFC 6455 §5.3), four bytes no one
 * could have foretold, drawn afresh for each frame. Nothing where a control frame's payload is
 * longer than {@link MOST_CONTROL_BYTES}.
 *
 * @throws {RangeError} where `key` is not four bytes
 */
export function frame(
    opcode: Opcode,
    payload: Uint8Array,
    key: Uint8Array,
): Uint8Array<ArrayBuffer> | undefined {
    if (key.length !== 4) {
        throw new RangeError('a key is four bytes');
    }
    return written(opcode, payload, key);
}

/**
 * `payload` as one whole frame a server sends, which it masks with no key (RFC 6455 §5.1). Nothing
 * where a control frame's payload is longer than {@link MOST_CONTROL_BYTES}.
 */
export function unmasked(opcode: Opcode, payload: Uint8Array): Uint8Array<ArrayBuffer> | undefined {
    return written(opcode, payload, undefined);
}

/** `payload` as one whole frame, masked with `key` where there is one, its length in as few bytes as hold it. */
function written(
    opcode: Opcode,
    payload: Uint8Array,
    key: Uint8Array | undefined,
): Uint8Array<ArrayBuffer> | undefined {
    const length = payload.length;
    if (controls(opcode) && length > MOST_CONTROL_BYTES) {
        return undefined;
    }
    const masked = key === undefined ? 0 : MASKED;
    const lengthBytes = lengthBytesOf(length);
    const keyed = key === undefined ? 0 : 4;
    const start = 2 + lengthBytes + keyed;
    const framed = new Uint8Array(start + length);
    const view = new DataView(framed.buffer);
    view.setUint8(0, FIN | NUMBERS[opcode]);
    if (lengthBytes === 0) {
        view.setUint8(1, masked | length);
    } else if (lengthBytes === 2) {
        view.setUint8(1, masked | 0x7e);
        view.setUint16(2, length);
    } else {
        view.setUint8(1, masked | 0x7f);
        view.setBigUint64(2, BigInt(length));
    }
    if (key === undefined) {
        framed.set(payload, start);
    } else {
        framed.set(key, start - 4);
        framed.set(masks(payload, key, 0), start);
    }
    return framed;
}

/** `bytes` masked, or unmasked, with `key`, from the byte `read` of the frame's payload: a key of four bytes repeats. */
function masks(bytes: Uint8Array, key: Uint8Array, read: number): Uint8Array<ArrayBuffer> {
    const view = new DataView(key.buffer, key.byteOffset, 4);
    return Uint8Array.from(bytes, (byte, index) => byte ^ view.getUint8((read + index) & 3));
}

/** What arrived whole: a text or binary message, a ping with what it carried, a pong, or a close with its code. */
export type Arrived =
    | { readonly kind: 'text'; readonly text: string }
    | { readonly kind: 'binary'; readonly bytes: Uint8Array<ArrayBuffer> }
    | { readonly kind: 'ping'; readonly bytes: Uint8Array<ArrayBuffer> }
    | { readonly kind: 'pong' }
    | { readonly kind: 'close'; readonly code: number | undefined };

/** Why what the other side sent cannot be read, by the name it has in every language. */
export type FaultKind = 'protocol' | 'not_text' | 'too_long';

/** The code a socket is closed with for each fault. */
const CODES: Readonly<Record<FaultKind, number>> = {
    protocol: 1002,
    not_text: 1007,
    too_long: 1009,
};

/**
 * Why what the other side sent cannot be read, which ends the socket: it is closed with
 * {@link FrameError.code}. It holds nothing of what was sent.
 */
export class FrameError extends Error implements Says {
    override readonly name = 'FrameError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The fault's name, the same in every language. */
    readonly kind: FaultKind;
    /** The code the socket is closed with: `1002`, `1007` or `1009`. */
    readonly code: number;
    /** What is wrong with a frame that breaks the protocol, in the words of every language; nothing for the others. */
    readonly why: string | undefined;

    /** @internal */
    constructor(kind: FaultKind, why?: Message) {
        const message = messageFor(kind, why);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.code = CODES[kind];
        this.why = why?.english;
    }
}

/** What a fault of `kind` says, or `why` a frame breaks the protocol, where it does. */
function messageFor(kind: FaultKind, why: Message | undefined): Message {
    if (why !== undefined) {
        return messages.faultProtocol(why);
    }
    return kind === 'not_text' ? messages.faultNotText() : messages.faultTooLong();
}

/**
 * How many bytes after the second a frame's length is written in: as few as hold it, none below
 * 126, two up to 65535, and eight past that.
 */
function lengthBytesOf(length: number): number {
    if (length < 126) {
        return 0;
    }
    return length <= 0xffff ? 2 : 8;
}

/** A refusal of a frame that breaks the protocol, for `why`. */
function broke(why: Message): FrameError {
    return new FrameError('protocol', why);
}

/**
 * A text checked for UTF-8 a byte at a time as it arrives, as RFC 3629 writes it: a byte that can
 * begin or go on with no character fails at once, and a character cut short is left for what
 * arrives next, or for the end.
 */
class Utf8 {
    /** How many bytes the character going on needs yet, and the range the next one is in. */
    #need = 0;
    #low = 0x80;
    #high = 0xbf;

    /** Whether `bytes` go on with the text as UTF-8. */
    took(bytes: Uint8Array): boolean {
        return bytes.every((byte) => this.#byte(byte));
    }

    /** Whether the text ends here, no character cut short, and is ready for the next. */
    ended(): boolean {
        const whole = this.#need === 0;
        this.#need = 0;
        return whole;
    }

    #byte(byte: number): boolean {
        if (this.#need > 0) {
            const fits = byte >= this.#low && byte <= this.#high;
            this.#need -= 1;
            this.#low = 0x80;
            this.#high = 0xbf;
            return fits;
        }
        if (byte < 0x80) {
            return true;
        }
        const begun = lead(byte);
        if (begun === undefined) {
            return false;
        }
        this.#need = begun.need;
        this.#low = begun.low;
        this.#high = begun.high;
        return true;
    }
}

/** How many bytes a character a lead begins needs after it, and the range the first of them is in. */
interface Lead {
    readonly need: number;
    readonly low: number;
    readonly high: number;
}

/**
 * What `byte` asks of the bytes after it, as the lead of a character of more than one byte, or
 * nothing where no character begins with it. The second byte of a few leads is narrower: none writes
 * a character in more bytes than it needs, a half of UTF-16's pairs, or one past U+10FFFF.
 */
function lead(byte: number): Lead | undefined {
    if (byte >= 0xc2 && byte <= 0xdf) {
        return { need: 1, low: 0x80, high: 0xbf };
    }
    if (byte >= 0xe0 && byte <= 0xef) {
        return {
            need: 2,
            low: byte === 0xe0 ? 0xa0 : 0x80,
            high: byte === 0xed ? 0x9f : 0xbf,
        };
    }
    if (byte >= 0xf0 && byte <= 0xf4) {
        return {
            need: 3,
            low: byte === 0xf0 ? 0x90 : 0x80,
            high: byte === 0xf4 ? 0x8f : 0xbf,
        };
    }
    return undefined;
}

/** A frame whose payload is being read. */
interface Reading {
    /** Its opcode, or `continuation` where it goes on with the message `#text` says the kind of. */
    readonly opcode: Opcode | 'continuation';
    readonly fin: boolean;
    left: number;
    readonly key: Uint8Array | undefined;
    read: number;
}

/**
 * The frames the other side sends: a server's, read from the bytes a client receives, or a
 * client's, each masked, read from the bytes a server receives.
 *
 * It takes what its side may: frames a server did not mask, or frames a client masked, with no
 * extension's bit set, control frames whole and short, a message begun only where none is going on,
 * and a close's code one that is sent. A message longer than `most` bytes is refused as its frame's
 * head says so, before its bytes are held, and a text message is checked for UTF-8 as its bytes
 * arrive. After a close, or a fault, nothing more is read. Any split of the same bytes gives the
 * same arrivals and the same fault.
 */
export class Frames {
    readonly #most: number;
    readonly #fromClient: boolean;
    /** The head being read, how many of its bytes are, and how many it has once its first two are judged. */
    readonly #head = new Uint8Array(14);
    #heard = 0;
    #size = 2;
    /** The opcode of the frame whose head is being read, once its first two bytes are judged. */
    #opcode: Opcode | 'continuation' = 'binary';
    #frame: Reading | undefined;
    /**
     * The parts of the message going on, and how many bytes they hold. Once a close or a fault ended
     * the socket there are none, and a message cut off is not held.
     */
    #message: Uint8Array[] | undefined = [];
    #length = 0;
    /** Whether the message going on is text, and nothing where none is going on. */
    #text: boolean | undefined;
    /** What is checked of the text message going on: how far into a character it is. */
    readonly #checked = new Utf8();
    /** The payload of the control frame being read. */
    #control: number[] = [];

    /** The frames a server sends, which a client reads, taking messages of up to `most` bytes. */
    constructor(most: number = MESSAGE, fromClient = false) {
        this.#most = most;
        this.#fromClient = fromClient;
    }

    /** The frames a client sends, each masked, which a server reads, taking messages of up to `most` bytes. */
    static fromClient(most: number = MESSAGE): Frames {
        return new Frames(most, true);
    }

    /** Whether a close or a fault ended the socket, so nothing more is read. */
    get over(): boolean {
        return this.#message === undefined;
    }

    /**
     * Reads `bytes`, the next received, and pushes onto `into` what each completes, in order.
     *
     * @throws {FrameError} where they cannot be read; what arrived before the fault is pushed first,
     *   and nothing is read after it
     */
    feed(bytes: Uint8Array, into: Arrived[]): void {
        let at = 0;
        let message = this.#message;
        while (message !== undefined) {
            const frame = this.#frame;
            if (frame === undefined) {
                const byte = bytes[at];
                if (byte === undefined) {
                    return;
                }
                this.#headed(byte);
                at += 1;
            } else if (frame.left > 0) {
                if (at === bytes.length) {
                    return;
                }
                const taken = Math.min(frame.left, bytes.length - at);
                this.#payload(frame, bytes.subarray(at, at + taken), message);
                at += taken;
            } else {
                this.#delivered(frame, message, into);
            }
            message = this.#message;
        }
    }

    /** Ends `frame`, whose payload is all read, and pushes onto `into` what it completes; a close ends the socket. */
    #delivered(frame: Reading, message: Uint8Array[], into: Arrived[]): void {
        this.#frame = undefined;
        const arrived = this.#ended(frame, message);
        if (arrived === undefined) {
            return;
        }
        into.push(arrived);
        if (arrived.kind === 'close') {
            this.#message = undefined;
        }
    }

    /** `fault`, which ends the socket. */
    #refused(fault: FrameError): never {
        this.#message = undefined;
        throw fault;
    }

    /** The byte at the head's `index`, which is read by then. */
    #at(index: number): number {
        return new DataView(this.#head.buffer).getUint8(index);
    }

    /** A byte of a frame's head, and the frame begun once its head is whole. */
    #headed(byte: number): void {
        this.#head.set([byte], this.#heard);
        this.#heard += 1;
        if (this.#heard === 2) {
            const fault = this.#judged();
            if (fault !== undefined) {
                this.#refused(fault);
            }
            this.#size = this.#lengthy() + this.#keyed();
        }
        if (this.#heard === this.#size) {
            this.#begun();
        }
    }

    /** How many bytes of the head come before the key: two, and as many of length as its second byte says. */
    #lengthy(): number {
        const code = this.#at(1) & 0x7f;
        if (code === 126) {
            return 4;
        }
        return code === 127 ? 10 : 2;
    }

    /** How many bytes of key the head ends with: four where it is a client's, which is masked. */
    #keyed(): number {
        return this.#fromClient ? 4 : 0;
    }

    /** The first two bytes of a frame's head held to what each side may send the other. */
    #judged(): FrameError | undefined {
        const first = this.#at(0);
        const second = this.#at(1);
        if ((first & RESERVED) !== 0) {
            return broke(messages.brokenExtended());
        }
        if (this.#fromClient && (second & MASKED) === 0) {
            return broke(messages.brokenUnmasked());
        }
        if (!this.#fromClient && (second & MASKED) !== 0) {
            return broke(messages.brokenMasked());
        }
        const bits = first & 0x0f;
        if (bits === CONTINUATION) {
            this.#opcode = 'continuation';
            return this.#text === undefined ? broke(messages.brokenUnbegun()) : undefined;
        }
        const opcode = opcodeOf(bits);
        if (opcode === undefined) {
            return broke(messages.brokenOpcode());
        }
        this.#opcode = opcode;
        if (controls(opcode) && (first & FIN) === 0) {
            return broke(messages.brokenFragmented());
        }
        if (controls(opcode) && (second & 0x7f) > MOST_CONTROL_BYTES) {
            return broke(messages.brokenLongControl());
        }
        if (!controls(opcode) && this.#text !== undefined) {
            return broke(messages.brokenUnfinished());
        }
        return undefined;
    }

    /** The frame its whole head begins, or the fault in its length. */
    #begun(): void {
        const length = this.#lengthOf();
        const first = this.#at(0);
        const opcode = this.#opcode;
        if (!controls(opcode)) {
            if (length > this.#most - this.#length) {
                this.#refused(new FrameError('too_long'));
            }
            if (opcode !== 'continuation') {
                this.#text = opcode === 'text';
            }
        }
        const key = this.#fromClient ? this.#head.slice(this.#heard - 4, this.#heard) : undefined;
        // The next head is read over this one, and no byte of it is read before it is written.
        this.#heard = 0;
        this.#frame = { opcode, fin: (first & FIN) !== 0, left: length, key, read: 0 };
    }

    /** The length the head gives the frame's payload, written in as few bytes as hold it (RFC 6455 §5.2). */
    #lengthOf(): number {
        const code = this.#at(1) & 0x7f;
        if (code < 126) {
            return code;
        }
        const length = this.#head
            .subarray(2, this.#lengthy())
            .reduce((sum, byte) => sum * 0x100 + byte, 0);
        if (code === 127 && this.#at(2) >= 0x80) {
            this.#refused(broke(messages.brokenHighBit()));
        }
        if (length < (code === 126 ? 126 : 0x10000)) {
            this.#refused(broke(messages.brokenLongLength()));
        }
        return length;
    }

    /** `bytes` of the frame's payload, unmasked where it is a client's, held as its kind is. */
    #payload(frame: Reading, bytes: Uint8Array, message: Uint8Array[]): void {
        const read =
            frame.key === undefined ? Uint8Array.from(bytes) : masks(bytes, frame.key, frame.read);
        frame.left -= read.length;
        frame.read += read.length;
        if (controls(frame.opcode)) {
            append(this.#control, read);
            return;
        }
        message.push(read);
        this.#length += read.length;
        if (this.#text === true && !this.#checked.took(read)) {
            this.#refused(new FrameError('not_text'));
        }
    }

    /** What a frame whose payload is all read ends, where it ends anything. */
    #ended(frame: Reading, message: Uint8Array[]): Arrived | undefined {
        const control = Uint8Array.from(this.#control);
        this.#control = [];
        switch (frame.opcode) {
            case 'ping':
                return { kind: 'ping', bytes: control };
            case 'pong':
                return { kind: 'pong' };
            case 'close':
                return this.#closed(control);
            default:
                return frame.fin ? this.#whole(message) : undefined;
        }
    }

    /** The message its last fragment ends, whose parts are let go of. */
    #whole(message: Uint8Array[]): Arrived {
        const bytes = joined(message.splice(0));
        const text = this.#text;
        this.#length = 0;
        this.#text = undefined;
        if (text !== true) {
            return { kind: 'binary', bytes };
        }
        // Checked as it arrived, but for a character its last fragment may cut short.
        if (!this.#checked.ended()) {
            this.#refused(new FrameError('not_text'));
        }
        return { kind: 'text', text: lossy(bytes) };
    }

    /** A close's payload read: nothing, or a code a close may carry and a reason that is UTF-8. */
    #closed(payload: Uint8Array): Arrived {
        if (payload.length === 0) {
            return { kind: 'close', code: undefined };
        }
        if (payload.length === 1) {
            this.#refused(broke(messages.brokenCutCode()));
        }
        const view = new DataView(payload.buffer);
        const code = view.getUint16(0);
        if (!sendable(code)) {
            this.#refused(broke(messages.brokenUnsentCode()));
        }
        if (textOf(payload.subarray(2)) === undefined) {
            this.#refused(new FrameError('not_text'));
        }
        return { kind: 'close', code };
    }
}
