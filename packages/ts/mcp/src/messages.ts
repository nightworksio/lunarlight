// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The name is of a tool, a resource or a prompt the server offers. */
export function reasonBadName(): said.Message {
    return new said.Message('mcp.reason.bad_name', 'a name or a URI is empty, too long, or holds a control character');
}

/** The name is of a tool, a resource or a prompt the server offers. */
export function reasonDuplicate(): said.Message {
    return new said.Message('mcp.reason.duplicate', 'a name or a URI is given twice');
}

/** The entries are the tools, the resources and the prompts a server offers. */
export function reasonTooMany(): said.Message {
    return new said.Message('mcp.reason.too_many', 'there are more entries than the limits take');
}

/** A schema says what a tool takes or gives, and JSON Schema is the name of the way it is written. */
export function reasonBadSchema(): said.Message {
    return new said.Message('mcp.reason.bad_schema', 'the schema is not a JSON Schema object this server reads');
}

/** A ticket is what the program names a request by that it still has to answer. */
export function reasonUnasked(): said.Message {
    return new said.Message('mcp.reason.unasked', 'the ticket names no request the session holds');
}

/** The outcome is what the program answers a request with. */
export function reasonMismatched(): said.Message {
    return new said.Message('mcp.reason.mismatched', 'the outcome is of another kind than what was asked');
}

/** A tool is something the program does when an assistant asks. */
export function reasonBadStructured(): said.Message {
    return new said.Message('mcp.reason.bad_structured', 'what the tool gave is not a JSON object within the limits');
}

/** A tool is something the program does when an assistant asks, and its output schema says what it promises to give. */
export function reasonOffSchema(): said.Message {
    return new said.Message('mcp.reason.off_schema', 'what the tool gave does not meet its output schema');
}

/** The outcome is what the program answers a request with. The revision is the version of the protocol the two sides speak. */
export function reasonUnsupported(): said.Message {
    return new said.Message('mcp.reason.unsupported', "the outcome holds what the session's revision has no form for");
}

/** The progress is a number that says how far a request is. */
export function reasonBadProgress(): said.Message {
    return new said.Message('mcp.reason.bad_progress', 'the progress is no finite number above the one before it');
}

/** The message is one between a client and the server. */
export function reasonTooLarge(): said.Message {
    return new said.Message('mcp.reason.too_large', 'the message is longer than the limits take');
}

/** The line is one a client wrote. UTF-8 is the name of an encoding of text and stays as it is. */
export function reasonNotUtf8(): said.Message {
    return new said.Message('mcp.reason.not_utf8', 'the line is not UTF-8');
}

/** The message is one the server writes, on a line of its own. */
export function reasonEmbeddedNewline(): said.Message {
    return new said.Message('mcp.reason.embedded_newline', 'the message holds a line end');
}

/** Origin is the name of a header, which says what page a request came from, and stays as it is. The gate is the list of those that may. */
export function reasonOrigin(): said.Message {
    return new said.Message('mcp.reason.origin', "the request's Origin is not one the gate allows");
}

/** The endpoint is the address of the server, and the method what a request asks to do, such as GET or POST. */
export function reasonMethod(): said.Message {
    return new said.Message('mcp.reason.method', "the endpoint does not take the request's method");
}

/** The endpoint is the address of the server. A request says which kinds of answer it takes. */
export function reasonNotAcceptable(): said.Message {
    return new said.Message('mcp.reason.not_acceptable', 'the request does not accept what the endpoint answers with');
}

/** A revision is a version of the protocol the two sides speak. */
export function reasonBadVersion(): said.Message {
    return new said.Message('mcp.reason.bad_version', 'the request names a revision of the protocol that is not spoken');
}

/** A session is what a client begins with the server, and names in each request. */
export function reasonBadSession(): said.Message {
    return new said.Message('mcp.reason.bad_session', "the request's session id is not written as one");
}

/** A session is what a client begins with the server, and names in each request. */
export function reasonNoSession(): said.Message {
    return new said.Message('mcp.reason.no_session', 'the request names no session');
}

/** A session is what a client begins with the server, and names in each request. */
export function reasonUnknownSession(): said.Message {
    return new said.Message('mcp.reason.unknown_session', 'the request names a session that is not held');
}

/** A stream is what a client is sent events in, each with an id of its own. */
export function reasonBadEventId(): said.Message {
    return new said.Message('mcp.reason.bad_event_id', "the event id is none of the stream's");
}

/** A stream is what a client is sent events in, each with an id of its own. */
export function reasonForgotten(): said.Message {
    return new said.Message('mcp.reason.forgotten', 'the events after the event id are kept no more');
}

/** A stream is what a client is sent events in. Its state is what the program keeps of it, as a text. */
export function reasonBadState(): said.Message {
    return new said.Message('mcp.reason.bad_state', 'the state is not what a stream writes');
}

/** A stream is what a client is sent events in. The wait is how long the client is asked to wait before it comes back. */
export function reasonBadRetry(): said.Message {
    return new said.Message('mcp.reason.bad_retry', 'the wait is longer than a stream can say');
}

/** The host is the machine or the platform the program runs on. */
export function reasonUnrandom(): said.Message {
    return new said.Message('mcp.reason.unrandom', 'the host gave no random bytes');
}

/** What is one of the messages under `reason`. The detail is one word, as a schema is written with: the name of a rule that is not met, such as required. */
export function partDetail(what: said.Message, detail: string): said.Message {
    return new said.Message('mcp.part.detail', `${what.english}: ${detail}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('detail', said.name(detail)),
    ]);
}
