// Why an event is not read, or not made, by the name each reason has in every language, and the
// words the Rust crate says it in.

/** Why an event is not read, or not made. */
export type Kind =
    | 'json'
    | 'repeated'
    | 'too_large'
    | 'too_deep'
    | 'too_many_extensions'
    | 'too_many_events'
    | 'not_an_event'
    | 'not_a_batch'
    | 'mode'
    | 'missing'
    | 'empty'
    | 'spec_version'
    | 'name'
    | 'type'
    | 'characters'
    | 'escape'
    | 'uri'
    | 'media_type'
    | 'time'
    | 'data'
    | 'both_data'
    | 'base64'
    | 'charset';

/** What each kind says, without where, in the order the crate declares them. */
const WORDS: Readonly<Record<Kind, string>> = {
    json: 'the document is not JSON',
    repeated: 'a name is given twice',
    too_large: 'the event is longer than is read',
    too_deep: 'the document nests deeper than is read',
    too_many_extensions: 'the event has more extensions than are read',
    too_many_events: 'the batch has more events than are read',
    not_an_event: 'the document is no JSON object',
    not_a_batch: 'the document is no JSON array',
    mode: 'the message is in a mode or a format that is not read',
    missing: 'a required attribute is missing',
    empty: 'the attribute is empty',
    spec_version: 'the event is of another version than 1.0',
    name: "an attribute's name is not one CloudEvents allows",
    type: 'the attribute is of a type it does not have',
    characters: 'the attribute holds a character none may hold',
    escape: "the header's value is not escaped as an attribute's is",
    uri: 'the attribute is no URI as RFC 3986 writes one',
    media_type: 'the attribute is no media type',
    time: 'the attribute is no moment as RFC 3339 writes one',
    data: 'the data is not of its media type',
    both_data: 'the event holds its data twice',
    base64: 'the data is not base64',
    charset: 'the data is in a character encoding that is not written',
};

/** Every kind, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Kind, string])[] = Object.entries(WORDS) as [
    Kind,
    string,
][];

/**
 * Why an event was not read or not made, the attribute it is about where it is about one, and in a
 * batch which event. It names an attribute and never says its value: an event may carry anything
 * its producer wrote, a credential included, and an error is the thing most often printed.
 */
export class CloudEventError extends Error {
    override readonly name = 'CloudEventError';
    /** The kind's name, the same in every language. */
    readonly kind: Kind;
    /**
     * The name of the attribute it is about, or `data` or `data_base64` where it is about the data.
     * Nothing where it is about the document or the message, or about a name that is none: that is
     * the producer's text, and not repeated.
     */
    readonly attribute: string | undefined;
    /** The place in its batch of the event it is about, the first being 0. */
    readonly event: number | undefined;

    /** @internal */
    constructor(kind: Kind, attribute?: string, event?: number) {
        const placed = event === undefined ? '' : `event ${event}: `;
        const about = attribute === undefined ? '' : `${attribute}: `;
        super(`${placed}${about}${WORDS[kind]}`);
        this.kind = kind;
        this.attribute = attribute;
        this.event = event;
    }
}
