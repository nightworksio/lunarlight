// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** An object is one of JSON: names with values. */
export function wantedObject(): said.Message {
    return new said.Message('cassette.wanted.object', 'an object');
}

/** A list is one of JSON. */
export function wantedList(): said.Message {
    return new said.Message('cassette.wanted.list', 'a list');
}

/** It is how a time is written, as in 2027-01-15T08:00:00Z. */
export function wantedTime(): said.Message {
    return new said.Message('cassette.wanted.time', 'a time in UTC and whole seconds');
}

/** The kind is the name of a way a request goes unanswered, such as `timed_out`. */
export function wantedFailure(): said.Message {
    return new said.Message('cassette.wanted.failure', 'a kind of failure');
}

/** A request was answered, or it failed. */
export function wantedAnswer(): said.Message {
    return new said.Message('cassette.wanted.answer', 'a request with either a response or a failure');
}

/** The method is that of a request of HTTP, such as GET. */
export function wantedMethod(): said.Message {
    return new said.Message('cassette.wanted.method', 'a method');
}

/** A login is a name and a password before the host of a URL, and a fragment what follows the #. */
export function wantedUrl(): said.Message {
    return new said.Message('cassette.wanted.url', 'an absolute URL without a login or a fragment');
}

/** It is how long a request took. */
export function wantedMilliseconds(): said.Message {
    return new said.Message('cassette.wanted.milliseconds', 'a number of milliseconds');
}

/** The status is the number a service answers with, such as 200. */
export function wantedStatus(): said.Message {
    return new said.Message('cassette.wanted.status', 'a status code');
}

/** The status is the number a service answers with. A final one is 200 or higher. */
export function wantedFinalStatus(): said.Message {
    return new said.Message('cassette.wanted.final_status', 'a final status code');
}

/** A header is a line of a request or an answer, and the words between the marks how one is written. */
export function wantedHeader(): said.Message {
    return new said.Message('cassette.wanted.header', 'a header, as `Name: value`');
}

/** `Content-Length` is the name of a header, a line of a request or an answer, and a body what follows the headers. */
export function wantedNoLength(): said.Message {
    return new said.Message('cassette.wanted.no_length', 'without `Content-Length`, which an empty body alone has');
}

/** `Content-Encoding` is the name of a header, a line of a request or an answer. */
export function wantedNoEncoding(): said.Message {
    return new said.Message('cassette.wanted.no_encoding', 'without `Content-Encoding`, which a text has not');
}

/** `true` is a value of JSON, and stays as it is. */
export function wantedTrue(): said.Message {
    return new said.Message('cassette.wanted.true', '`true`');
}

/** The body of a request or an answer is written as pieces of text. */
export function wantedPiece(): said.Message {
    return new said.Message('cassette.wanted.piece', 'a piece of text');
}

/** Base64 is a way to write bytes as text. */
export function wantedBase64(): said.Message {
    return new said.Message('cassette.wanted.base64', 'bytes in base64');
}

/** A body is what a request or an answer holds after its headers. */
export function wantedOmitted(): said.Message {
    return new said.Message('cassette.wanted.omitted', 'a reason to leave a body out');
}

/** A body is what a request or an answer holds after its headers. The names stay as they are. */
export function wantedBody(): said.Message {
    return new said.Message('cassette.wanted.body', 'a body in one of its forms: `text`, `base64` or `omitted`');
}

/** A cassette is a file of requests and their answers, which a test is run against again. */
export function readTooLong(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('cassette.read.too_long', 'the cassette is longer than 1 byte', given);
    }
    return new said.Message('cassette.read.too_long', `the cassette is longer than ${limit} bytes`, given);
}

/** JSON is the format a cassette is written in. */
export function readNotJson(): said.Message {
    return new said.Message('cassette.read.not_json', 'the cassette is not JSON');
}

/** The versions are numbers of the format, and not of a program. */
export function readVersion(found: number | bigint, version: number | bigint): said.Message {
    return new said.Message('cassette.read.version', `the cassette is of version ${found}, and this reads version ${version} only`, [
        said.publicly('found', said.whole(found)),
        said.publicly('version', said.whole(version)),
    ]);
}

/** The version is a number of the format, and not of a program. */
export function readNoVersion(version: number | bigint): said.Message {
    return new said.Message('cassette.read.no_version', `the cassette says no version that is a whole number, and this reads version ${version} only`, [
        said.publicly('version', said.whole(version)),
    ]);
}

/** The place is a path in the file, such as `exchanges[0].request.url`. Wanted is one of the messages under `wanted`. */
export function readInvalid(place: string, wanted: said.Message): said.Message {
    return new said.Message('cassette.read.invalid', `${place} in the cassette is not ${wanted.english}`, [
        said.publicly('place', said.text(place)),
        said.publicly('wanted', said.nested(wanted.said)),
    ]);
}

/** What is the message `read.invalid`. The name is one of the format's own. */
export function readMeant(what: said.Message, meant: string): said.Message {
    return new said.Message('cassette.read.meant', `${what.english}; did you mean \`${meant}\`?`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('meant', said.text(meant)),
    ]);
}

/** A credential is a text a program proves itself by, such as a key. The places are lines, each saying where one is, in English. */
export function refusedLeak(places: string): said.Message {
    return new said.Message('cassette.refused.leak', `the cassette would hold a credential:${places}`, [
        said.privately('places', said.text(places)),
    ]);
}

/** The reason is that of the program that takes credentials out of a text, in English. */
export function refusedRules(why: string): said.Message {
    return new said.Message('cassette.refused.rules', why, [
        said.privately('why', said.text(why)),
    ]);
}

/** An exchange is a request with its answer, and its number counts from 0. */
export function placeUrl(exchange: number | bigint): said.Message {
    return new said.Message('cassette.place.url', `exchange ${exchange}, in the URL`, [
        said.publicly('exchange', said.whole(exchange)),
    ]);
}

/** An exchange is a request with its answer, and its number counts from 0. The name is that of a header, a line of a request or an answer. */
export function placeHeaderRequest(exchange: number | bigint, name: string): said.Message {
    return new said.Message('cassette.place.header.request', `exchange ${exchange}, in a header of the request: ${name}`, [
        said.publicly('exchange', said.whole(exchange)),
        said.privately('name', said.text(name)),
    ]);
}

/** An exchange is a request with its answer, and its number counts from 0. The name is that of a header, a line of a request or an answer. */
export function placeHeaderResponse(exchange: number | bigint, name: string): said.Message {
    return new said.Message('cassette.place.header.response', `exchange ${exchange}, in a header of the response: ${name}`, [
        said.publicly('exchange', said.whole(exchange)),
        said.privately('name', said.text(name)),
    ]);
}

/** An exchange is a request with its answer, and its number counts from 0. A body is what follows the headers. */
export function placeBodyRequest(exchange: number | bigint): said.Message {
    return new said.Message('cassette.place.body.request', `exchange ${exchange}, in the body of the request`, [
        said.publicly('exchange', said.whole(exchange)),
    ]);
}

/** An exchange is a request with its answer, and its number counts from 0. A body is what follows the headers. */
export function placeBodyResponse(exchange: number | bigint): said.Message {
    return new said.Message('cassette.place.body.response', `exchange ${exchange}, in the body of the response`, [
        said.publicly('exchange', said.whole(exchange)),
    ]);
}

/** A cassette is a file of requests and their answers, which a test is run against again. The lines name each request that differs, in English. */
export function strayedDiffers(lines: string): said.Message {
    return new said.Message('cassette.strayed.differs', `what was asked is not what the cassette holds${lines}`, [
        said.privately('lines', said.text(lines)),
    ]);
}

/** A cassette is a file of requests and their answers, which a test is run against again. The request is a method and a URL. */
export function strayedUnmatched(request: string): said.Message {
    return new said.Message('cassette.strayed.unmatched', `asked, and not recorded: ${request}`, [
        said.privately('request', said.text(request)),
    ]);
}

/** A cassette is a file of requests and their answers, which a test is run against again. The request is a method and a URL. An exchange is a request with its answer, and its number counts from 0. */
export function strayedUnused(request: string, exchange: number | bigint): said.Message {
    return new said.Message('cassette.strayed.unused', `recorded, and not asked: ${request} (exchange ${exchange})`, [
        said.privately('request', said.text(request)),
        said.publicly('exchange', said.whole(exchange)),
    ]);
}
