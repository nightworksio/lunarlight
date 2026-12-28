// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The document is what somebody sent as an event. */
export function kindJson(): said.Message {
    return new said.Message('cloudevents.kind.json', 'the document is not JSON');
}

/** The name is of an attribute of an event, or of a member of the JSON it is written in. */
export function kindRepeated(): said.Message {
    return new said.Message('cloudevents.kind.repeated', 'a name is given twice');
}

/** An event says that something happened, and is what somebody sent. */
export function kindTooLarge(): said.Message {
    return new said.Message('cloudevents.kind.too_large', 'the event is longer than is read');
}

/** The document is JSON, whose lists and objects stand within each other. */
export function kindTooDeep(): said.Message {
    return new said.Message('cloudevents.kind.too_deep', 'the document nests deeper than is read');
}

/** An event says that something happened, and an extension is an attribute of it that the standard does not name. */
export function kindTooManyExtensions(): said.Message {
    return new said.Message('cloudevents.kind.too_many_extensions', 'the event has more extensions than are read');
}

/** A batch is a list of events sent in one. */
export function kindTooManyEvents(): said.Message {
    return new said.Message('cloudevents.kind.too_many_events', 'the batch has more events than are read');
}

/** The document is what somebody sent as an event. */
export function kindNotAnEvent(): said.Message {
    return new said.Message('cloudevents.kind.not_an_event', 'the document is no JSON object');
}

/** The document is what somebody sent as a list of events. */
export function kindNotABatch(): said.Message {
    return new said.Message('cloudevents.kind.not_a_batch', 'the document is no JSON array');
}

/** The message carries an event, and its mode is whether its attributes are in the headers or in the body. */
export function kindMode(): said.Message {
    return new said.Message('cloudevents.kind.mode', 'the message is in a mode or a format that is not read');
}

/** An attribute is a name with a value that says something of an event. */
export function kindMissing(): said.Message {
    return new said.Message('cloudevents.kind.missing', 'a required attribute is missing');
}

/** An attribute is a name with a value that says something of an event. */
export function kindEmpty(): said.Message {
    return new said.Message('cloudevents.kind.empty', 'the attribute is empty');
}

/** The version is that of the standard the event is written by. */
export function kindSpecVersion(): said.Message {
    return new said.Message('cloudevents.kind.spec_version', 'the event is of another version than 1.0');
}

/** An attribute is a name with a value that says something of an event. CloudEvents is the name of the standard it is written by. */
export function kindName(): said.Message {
    return new said.Message('cloudevents.kind.name', "an attribute's name is not one CloudEvents allows");
}

/** An attribute is a name with a value that says something of an event, and its type is whether that is a text, a number or something else. */
export function kindType(): said.Message {
    return new said.Message('cloudevents.kind.type', 'the attribute is of a type it does not have');
}

/** An attribute is a name with a value that says something of an event. */
export function kindCharacters(): said.Message {
    return new said.Message('cloudevents.kind.characters', 'the attribute holds a character none may hold');
}

/** The header is one of a request that carries an event, and holds an attribute of it. */
export function kindEscape(): said.Message {
    return new said.Message('cloudevents.kind.escape', "the header's value is not escaped as an attribute's is");
}

/** An attribute is a name with a value that says something of an event. RFC 3986 is the standard an address is written by. */
export function kindUri(): said.Message {
    return new said.Message('cloudevents.kind.uri', 'the attribute is no URI as RFC 3986 writes one');
}

/** An attribute is a name with a value that says something of an event. A media type says what kind of data something is, such as text/plain. */
export function kindMediaType(): said.Message {
    return new said.Message('cloudevents.kind.media_type', 'the attribute is no media type');
}

/** An attribute is a name with a value that says something of an event. RFC 3339 is the standard a moment is written by. */
export function kindTime(): said.Message {
    return new said.Message('cloudevents.kind.time', 'the attribute is no moment as RFC 3339 writes one');
}

/** The data is that of an event. A media type says what kind of data something is, such as text/plain. */
export function kindData(): said.Message {
    return new said.Message('cloudevents.kind.data', 'the data is not of its media type');
}

/** The data is that of an event, which may be given as it is or as base64. */
export function kindBothData(): said.Message {
    return new said.Message('cloudevents.kind.both_data', 'the event holds its data twice');
}

/** The data is that of an event. The name base64 is of a way to write bytes as text. */
export function kindBase64(): said.Message {
    return new said.Message('cloudevents.kind.base64', 'the data is not base64');
}

/** The data is that of an event. A character encoding is a way to write text as bytes, such as UTF-8. */
export function kindCharset(): said.Message {
    return new said.Message('cloudevents.kind.charset', 'the data is in a character encoding that is not written');
}

/** What is one of the messages under `kind`. The attribute is the name of the one it is about. */
export function partAttribute(attribute: string, what: said.Message): said.Message {
    return new said.Message('cloudevents.part.attribute', `${attribute}: ${what.english}`, [
        said.publicly('attribute', said.text(attribute)),
        said.publicly('what', said.nested(what.said)),
    ]);
}

/** What is a message of its own that says what is wrong with an event. The number is the event's place in the list it was sent in, counted from 0. */
export function partEvent(event: number | bigint, what: said.Message): said.Message {
    return new said.Message('cloudevents.part.event', `event ${event}: ${what.english}`, [
        said.publicly('event', said.whole(event)),
        said.publicly('what', said.nested(what.said)),
    ]);
}
