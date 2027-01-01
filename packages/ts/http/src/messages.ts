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
