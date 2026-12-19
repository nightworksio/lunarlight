/**
 * A WebSocket's values, as the Rust crate `lunarlight-socket` reads and writes them, with no
 * connection of their own: a Worker's `WebSocket` is the host's, and a server that frames its own
 * bytes takes these.
 *
 * - {@link Frames} reads the frames the other side sends, a server's or a client's, fed in chunks
 *   however the transport cut them, within a bound on one message; {@link frame} and
 *   {@link unmasked} write a client's and a server's, and {@link sendable} and {@link closing} say
 *   which close codes are sent.
 * - {@link Handshake} says how a socket is opened, and {@link Place} where its URL leads, read once
 *   for every reader, or refused with a {@link NotASocket}.
 * - {@link Dial} says where a connection goes and how it is secured as it opens, or a
 *   {@link NotADial} why none can be made.
 * - A {@link FrameError} names its fault by the word every language uses, and the code the socket
 *   is closed with.
 */

export { NotADial, type NotADialKind, Dial } from './dial.ts';
export {
    type Arrived,
    CONTROL,
    type FaultKind,
    FrameError,
    Frames,
    type Opcode,
    closing,
    frame,
    sendable,
    unmasked,
} from './frame.ts';
export { type Given, Handshake, MESSAGE } from './handshake.ts';
export { NotASocket, type NotASocketKind, Place } from './place.ts';
