// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A frame is one message of the platform's gateway, a connection kept open to it. */
export function reasonUnreadable(): said.Message {
    return new said.Message('gateway.reason.unreadable', 'the frame is not JSON');
}

/** A frame is one message of the platform's gateway, a connection kept open to it. The session is what keeps the connection. */
export function reasonTooLarge(): said.Message {
    return new said.Message('gateway.reason.too_large', 'the frame is longer than the session reads');
}

/** A frame is one message of the platform's gateway, a connection kept open to it. */
export function reasonTooDeep(): said.Message {
    return new said.Message('gateway.reason.too_deep', 'the frame nests deeper than the session reads');
}

/** A frame is one message of the platform's gateway, a connection kept open to it. */
export function reasonRepeated(): said.Message {
    return new said.Message('gateway.reason.repeated', 'the frame names a member twice');
}

/** A frame is one message of the platform's gateway, a connection kept open to it. */
export function reasonMalformed(): said.Message {
    return new said.Message('gateway.reason.malformed', 'the frame is not written as the platform writes one');
}

/** The platform is Discord or Slack, and the connection its gateway. */
export function reasonClosed(): said.Message {
    return new said.Message('gateway.reason.closed', 'the platform closed the connection, and reconnecting cannot help');
}

/** Socket Mode is Slack's gateway, and the app the one the session is for. */
export function reasonDisabled(): said.Message {
    return new said.Message('gateway.reason.disabled', 'Socket Mode is turned off for the app');
}

/** The token is what says who connects. */
export function reasonRefused(): said.Message {
    return new said.Message('gateway.reason.refused', 'the platform refused the token or the request for a connection');
}

/** The host is where the platform is asked for a connection, which a policy may not let a request reach. */
export function reasonUnreachable(): said.Message {
    return new said.Message('gateway.reason.unreachable', 'the request for a connection may not reach its host');
}

/** The address is where the platform said to connect. */
export function reasonOutside(): said.Message {
    return new said.Message('gateway.reason.outside', 'the platform named an address outside the domains the session may connect to');
}

/** wss is the scheme of an encrypted WebSocket address, and stays as it is. */
export function reasonBadUrl(): said.Message {
    return new said.Message('gateway.reason.bad_url', 'the URL is not a wss address with a host');
}

/** User-Agent is the name of a header, and stays as it is. */
export function reasonBadAgent(): said.Message {
    return new said.Message('gateway.reason.bad_agent', 'the User-Agent is empty, or holds a byte its header cannot carry');
}

/** It is the gateway's connection. */
export function reasonNotReady(): said.Message {
    return new said.Message('gateway.reason.not_ready', 'there is no connection ready to send on');
}

/** It is a frame to send on the gateway. */
export function reasonBadPayload(): said.Message {
    return new said.Message('gateway.reason.bad_payload', 'what was to be sent is not JSON');
}

/** It is a frame to send on the gateway. */
export function reasonOversized(): said.Message {
    return new said.Message('gateway.reason.oversized', 'what was to be sent is longer than the platform takes');
}

/** It is a frame of a kind the session sends of its own accord. */
export function reasonReserved(): said.Message {
    return new said.Message('gateway.reason.reserved', 'the session sends that itself');
}

/** A rate limit is how many frames a platform takes in a while. */
export function reasonLimited(): said.Message {
    return new said.Message('gateway.reason.limited', "sending more now would pass the platform's rate limit");
}

/** What is one of the messages under `reason`. The byte is where in the frame it went wrong, counted from 0. */
export function partAt(what: said.Message, at: number | bigint): said.Message {
    return new said.Message('gateway.part.at', `${what.english}, at byte ${at}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('at', said.whole(at)),
    ]);
}

/** What is one of the messages under `reason`, or one around it. A close code is the number a WebSocket connection is closed with. */
export function partCode(what: said.Message, code: number | bigint): said.Message {
    return new said.Message('gateway.part.code', `${what.english}, with close code ${code}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('code', said.whole(code)),
    ]);
}

/** What is one of the messages under `reason`, or one around it. The status is the number the platform answered with. */
export function partStatus(what: said.Message, status: number | bigint): said.Message {
    return new said.Message('gateway.part.status', `${what.english}, with status ${status}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('status', said.whole(status)),
    ]);
}

/** What is one of the messages under `reason`, or one around it. What was said is the platform's code for its refusal, such as invalid_auth, and stays as it is. */
export function partSaid(what: said.Message, said_: string): said.Message {
    return new said.Message('gateway.part.said', `${what.english}, saying ${said_}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('said', said.text(said_)),
    ]);
}

/** What is one of the messages under `reason`, or one around it. The milliseconds are how long until the rate limit lets one more through. */
export function partWait(what: said.Message, millis: number | bigint): said.Message {
    return new said.Message('gateway.part.wait', `${what.english}, for ${millis} ms more`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('millis', said.whole(millis)),
    ]);
}
