// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The host and the port are those of a connection the program makes. The reason is a message of its own. */
export function dialHost(reason: said.Message): said.Message {
    return new said.Message('socket.dial.host', `the host is neither an address nor a host name: ${reason.english}`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** The host and the port are those of a connection the program makes. */
export function dialPort(): said.Message {
    return new said.Message('socket.dial.port', 'port 0 is no port a connection is made to');
}

/** It is said of the address of a WebSocket, a connection that stays open. ws: and wss: are what one begins with, and stay as they are. */
export function urlScheme(): said.Message {
    return new said.Message('socket.url.scheme', 'it is no ws: or wss: URL');
}

/** It is said of the address of a WebSocket, a connection that stays open. A header is a line at the head of a request. */
export function urlUser(): said.Message {
    return new said.Message('socket.url.user', 'it names a user, and a credential goes in a header');
}

/** It is said of the address of a WebSocket, a connection that stays open. */
export function urlHost(): said.Message {
    return new said.Message('socket.url.host', 'its host cannot be read');
}

/** It is said of the address of a WebSocket, a connection that stays open. */
export function urlPort(): said.Message {
    return new said.Message('socket.url.port', 'its port cannot be read');
}

/** It is said of the address of a WebSocket, a connection that stays open. A query is what follows its question mark. */
export function urlTarget(): said.Message {
    return new said.Message('socket.url.target', 'its path or query cannot be sent as it is written');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. The reason is one of the messages under `broken`. */
export function faultProtocol(reason: said.Message): said.Message {
    return new said.Message('socket.fault.protocol', `the other side broke the WebSocket protocol: ${reason.english}`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. UTF-8 is how text is written in bytes. */
export function faultNotText(): said.Message {
    return new said.Message('socket.fault.not_text', 'the other side sent text that is not UTF-8');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. */
export function faultTooLong(): said.Message {
    return new said.Message('socket.fault.too_long', 'the other side sent a message longer than is taken');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenExtended(): said.Message {
    return new said.Message('socket.broken.extended', 'a frame has a bit set that no extension agreed on');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenUnmasked(): said.Message {
    return new said.Message('socket.broken.unmasked', 'a frame from the client is not masked');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenMasked(): said.Message {
    return new said.Message('socket.broken.masked', 'a frame from the server is masked');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenUnbegun(): said.Message {
    return new said.Message('socket.broken.unbegun', 'a frame goes on with a message that was never begun');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenOpcode(): said.Message {
    return new said.Message('socket.broken.opcode', "a frame's opcode is one kept for later");
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenFragmented(): said.Message {
    return new said.Message('socket.broken.fragmented', 'a control frame is cut into fragments');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenLongControl(): said.Message {
    return new said.Message('socket.broken.long_control', 'a control frame is longer than 125 bytes');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenUnfinished(): said.Message {
    return new said.Message('socket.broken.unfinished', 'a message is begun before the one going on has ended');
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenLongLength(): said.Message {
    return new said.Message('socket.broken.long_length', "a frame's length is written longer than it needs");
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenHighBit(): said.Message {
    return new said.Message('socket.broken.high_bit', "a frame's length has its highest bit set");
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenCutCode(): said.Message {
    return new said.Message('socket.broken.cut_code', "a close's code is cut short");
}

/** A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`. */
export function brokenUnsentCode(): said.Message {
    return new said.Message('socket.broken.unsent_code', 'a close carries a code that is never sent');
}
