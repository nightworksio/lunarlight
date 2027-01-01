// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The URL is one the program was given to send a credential to. */
export function baseCharacter(): said.Message {
    return new said.Message('http.base.character', 'the URL holds a character a URL writes encoded');
}

/** ASCII is the set of plain Latin letters, and `xn--` begins a name written in it. The name lunarlight-idna is a program library. */
export function baseHostNotAscii(): said.Message {
    return new said.Message('http.base.host_not_ascii', 'the URL has a host past ASCII: write it in its ASCII form (xn--), which lunarlight-idna gives');
}

/** A URL begins with its scheme, which is https or http here. */
export function baseScheme(): said.Message {
    return new said.Message('http.base.scheme', 'the URL is neither https nor http');
}

/** Plain http is read by anybody on the way, so a credential is sent so to a few hosts alone. */
export function basePlain(): said.Message {
    return new said.Message('http.base.plain', 'the URL is plain http to a host it may not be sent to');
}

/** A URL can hold a name and a password before its host. */
export function baseLogin(): said.Message {
    return new said.Message('http.base.login', 'the URL has a login in it');
}

/** The host is the name of the machine a URL leads to, and the port a number after it. */
export function baseHost(): said.Message {
    return new said.Message('http.base.host', 'the URL has no host that every reader finds, or a port that is not a number up to 65535');
}

/** A query is what follows the question mark of a URL. */
export function baseQuery(): said.Message {
    return new said.Message('http.base.query', 'the URL has a query');
}

/** A fragment is what follows the # of a URL. */
export function baseFragment(): said.Message {
    return new said.Message('http.base.fragment', 'the URL has a fragment');
}

/** A credential is a text the program proves itself by, such as a key. It is sent in a header, a line at the head of a request. */
export function credentialRefused(): said.Message {
    return new said.Message('http.credential.refused', 'the credential is empty, or holds a character its header cannot carry as it is written');
}

/** The name is one a security header holds, such as the name of a group a browser reports to. A header is a line at the head of an answer. */
export function nameRefused(): said.Message {
    return new said.Message('http.name.refused', 'the name is empty or holds a character its header has no place for');
}

/** A credential is a text the program proves itself by, such as a key. It is sent in a header, a line at the head of a request. */
export function explainedCredentialWhat(): said.Sentence {
    return new said.Sentence('http.explained.credential.what', 'A credential could not be carried in a header as it is.');
}

/** A credential is a text the program proves itself by, such as a key. It is sent in a header, a line at the head of a request. */
export function explainedCredentialMeans(): said.Sentence {
    return new said.Sentence('http.explained.credential.means', 'No request carries it, so it is sent nowhere.');
}

/** A credential is a text the program proves itself by, such as a key. It is sent in a header, a line at the head of a request. */
export function explainedCredentialTodo(): said.Sentence {
    return new said.Sentence('http.explained.credential.todo', 'Give it as it was issued, of printable ASCII and spaces with no space or line end at either end, as the detail says.');
}

/** A service is what a request was sent to. */
export function explainedServiceUnasked(): said.Sentence {
    return new said.Sentence('http.explained.service.unasked', 'Nothing was asked of the service.');
}

/** A service is what a request was sent to. */
export function explainedServiceUnused(): said.Sentence {
    return new said.Sentence('http.explained.service.unused', 'Nothing the service answered was used.');
}

/** A service is what a request was sent to. */
export function explainedServiceUnansweredWhat(): said.Sentence {
    return new said.Sentence('http.explained.service.unanswered.what', 'The service did not answer.');
}

/** The request is the one sent to a service. */
export function explainedServiceUnansweredMeans(): said.Sentence {
    return new said.Sentence('http.explained.service.unanswered.means', 'The request may or may not have reached it.');
}

/** A service is what a request was sent to. */
export function explainedServiceUnansweredTodo(): said.Sentence {
    return new said.Sentence('http.explained.service.unanswered.todo', 'Check that the service can be reached from here, then try again.');
}

/** The answer is the service's. */
export function explainedServiceUnreadWhat(): said.Sentence {
    return new said.Sentence('http.explained.service.unread.what', "The service's answer cannot be read.");
}

/** A service is what a request was sent to. */
export function explainedServiceUnreadTodo(): said.Sentence {
    return new said.Sentence('http.explained.service.unread.todo', 'Try again later, and report the service if it answers the same.');
}

/** The service is what a request was sent to. The reason is the program's own words, in English. */
export function unansweredUnsendable(url: string, reason: string): said.Message {
    return new said.Message('http.unanswered.unsendable', `${url} cannot be sent as it is written: ${reason}`, [
        said.privately('url', said.text(url)),
        said.privately('reason', said.text(reason)),
    ]);
}

/** The service is what a request was sent to. The reason is the program's own words, in English. */
export function unansweredRefused(url: string, reason: string): said.Message {
    return new said.Message('http.unanswered.refused', `${url} may not be reached: ${reason}`, [
        said.privately('url', said.text(url)),
        said.privately('reason', said.text(reason)),
    ]);
}

/** The service is what a request was sent to. The reason is the program's own words, in English. */
export function unansweredUnconnected(url: string, reason: string): said.Message {
    return new said.Message('http.unanswered.unconnected', `${url} could not be reached: ${reason}`, [
        said.privately('url', said.text(url)),
        said.privately('reason', said.text(reason)),
    ]);
}

/** The service is what a request was sent to. The reason is the program's own words, in English. */
export function unansweredBroken(url: string, reason: string): said.Message {
    return new said.Message('http.unanswered.broken', `${url} broke off before it answered: ${reason}`, [
        said.privately('url', said.text(url)),
        said.privately('reason', said.text(reason)),
    ]);
}

/** The service is what a request was sent to. The reason is the program's own words, in English. */
export function unansweredTimedOut(url: string, reason: string): said.Message {
    return new said.Message('http.unanswered.timed_out', `${url} did not answer in time: ${reason}`, [
        said.privately('url', said.text(url)),
        said.privately('reason', said.text(reason)),
    ]);
}

/** The fault is a message of its own, and says that an answer is longer than is read. */
export function answerLimit(fault: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('http.answer.limit', `${fault.english}, which is ${most} byte`, given);
    }
    return new said.Message('http.answer.limit', `${fault.english}, which is ${most} bytes`, given);
}

/** A service is what a request was sent to. The fault is a message of its own. The status is the number a service answers with. */
export function answerStatus(fault: said.Message, status: number | bigint): said.Message {
    return new said.Message('http.answer.status', `${fault.english} (${status})`, [
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('status', said.whole(status)),
    ]);
}

/** The fault is a message of its own. What is said is what the service answered of it, in its own words. */
export function answerSaid(fault: said.Message, said_: string): said.Message {
    return new said.Message('http.answer.said', `${fault.english}: ${said_}`, [
        said.publicly('fault', said.nested(fault.said)),
        said.privately('said', said.text(said_)),
    ]);
}

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. */
export function traceparentMalformed(): said.Message {
    return new said.Message('http.traceparent.malformed', 'the traceparent is not of the form W3C Trace Context writes');
}

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. */
export function traceparentForbiddenVersion(): said.Message {
    return new said.Message('http.traceparent.forbidden_version', 'the traceparent is of the version ff, which is none');
}

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. The flags are its last field. */
export function traceparentTrailing(): said.Message {
    return new said.Message('http.traceparent.trailing', 'the traceparent of version 00 has more after its flags');
}

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. */
export function traceparentZeroTraceId(): said.Message {
    return new said.Message('http.traceparent.zero_trace_id', 'the traceparent names a trace that is all zero');
}

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. The parent is the part of the trace the request was made in. */
export function traceparentZeroParentId(): said.Message {
    return new said.Message('http.traceparent.zero_parent_id', 'the traceparent names a parent that is all zero');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateMember(): said.Message {
    return new said.Message('http.tracestate.member', 'a member of the tracestate has no `=`');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateKey(): said.Message {
    return new said.Message('http.tracestate.key', 'a key of the tracestate is not of the form W3C Trace Context writes');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateValue(): said.Message {
    return new said.Message('http.tracestate.value', 'a value of the tracestate is not of the form W3C Trace Context writes');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateRepeated(): said.Message {
    return new said.Message('http.tracestate.repeated', 'a key of the tracestate is given twice');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateTooMany(): said.Message {
    return new said.Message('http.tracestate.too_many', 'the tracestate holds more than 32 members');
}
