// Why an event is not read, or not made, by the name each reason has in every language, and the
// words the Rust crate says it in.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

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
const SAID: Readonly<Record<Kind, () => Message>> = {
    json: messages.kindJson,
    repeated: messages.kindRepeated,
    too_large: messages.kindTooLarge,
    too_deep: messages.kindTooDeep,
    too_many_extensions: messages.kindTooManyExtensions,
    too_many_events: messages.kindTooManyEvents,
    not_an_event: messages.kindNotAnEvent,
    not_a_batch: messages.kindNotABatch,
    mode: messages.kindMode,
    missing: messages.kindMissing,
    empty: messages.kindEmpty,
    spec_version: messages.kindSpecVersion,
    name: messages.kindName,
    type: messages.kindType,
    characters: messages.kindCharacters,
    escape: messages.kindEscape,
    uri: messages.kindUri,
    media_type: messages.kindMediaType,
    time: messages.kindTime,
    data: messages.kindData,
    both_data: messages.kindBothData,
    base64: messages.kindBase64,
    charset: messages.kindCharset,
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What `kind` says, without where. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/**
 * Why an event was not read or not made, the attribute it is about where it is about one, and in a
 * batch which event. It names an attribute and never says its value: an event may carry anything
 * its producer wrote, a credential included, and an error is the thing most often printed.
 */
export class CloudEventError extends Error implements Says {
    override readonly name = 'CloudEventError';
    /** What it says, in no language. */
    readonly said: Said;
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
        const what = SAID[kind]();
        const about = attribute === undefined ? what : messages.partAttribute(attribute, what);
        const message = event === undefined ? about : messages.partEvent(event, about);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.attribute = attribute;
        this.event = event;
    }
}
