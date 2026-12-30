// An event: its attributes, each held to its type as it is given, and its data.

import { byBytes, trimmed } from '@nightworksio/lunarlight-shared';
import { MediaType } from '@nightworksio/lunarlight-http';
import { isDateTime, isUri, isUriReference } from '@nightworksio/lunarlight-schema/formats';
import { inspectedAs } from '@nightworksio/lunarlight-secret';
import { SpanContext, TRACEPARENT, TRACESTATE } from '@nightworksio/lunarlight-trace';

import type { Data } from './data.ts';
import { CloudEventError } from './error.ts';
import type { Limits } from './limits.ts';
import { type Value, held, named, written } from './value.ts';

/** The one version of the specification read and written here, as `specversion` says it. */
export const SPEC_VERSION = '1.0';

/** The attribute that says the version, which an event here has by being one. */
export const SPECVERSION = 'specversion';

/** The attributes the specification defines beside the version, in the order they are written. */
const OWN = ['id', 'source', 'type', 'datacontenttype', 'dataschema', 'subject', 'time'] as const;

/** The specification's attributes of one event, each held to its rule. */
interface Own {
    readonly id: string;
    readonly source: string;
    readonly type: string;
    readonly datacontenttype?: string;
    readonly dataschema?: string;
    readonly subject?: string;
    readonly time?: string;
}

/** Every name no extension takes: `data` is the member a document holds the data in. */
const TAKEN: ReadonlySet<string> = new Set([SPECVERSION, 'data', ...OWN]);

/** What an event is made of. */
export interface EventParts {
    /** What tells it from every other event of its source. */
    readonly id: string;
    /** Where it happened: a reference to a URI. */
    readonly source: string;
    /**
     * What happened, by a name that starts with a domain of whoever defines it, as
     * `com.example.order.placed`.
     */
    readonly type: string;
    /** The media type of its data. A value of JSON without one is `application/json`. */
    readonly datacontenttype?: string | undefined;
    /** The schema its data is as: a URI with a scheme and no fragment. */
    readonly dataschema?: string | undefined;
    /** The thing of its source it is about, such as the name of a file. */
    readonly subject?: string | undefined;
    /** When it happened, as RFC 3339 writes a moment. It is kept as it is written. */
    readonly time?: string | undefined;
    /** Every other attribute, by its name of lower-case letters and digits. */
    readonly extensions?: Readonly<Record<string, Value>> | undefined;
    /** Its data. */
    readonly data?: Data | undefined;
}

/**
 * An event of CloudEvents 1.0. Each attribute is held to the specification's rule for it as the
 * event is made, so an event there is can be written, in either form.
 *
 * It shows its id, its type, the names of its other attributes and how much data it has: a source
 * and an extension may hold a login or a signed address, and the data anything.
 */
export class CloudEvent {
    readonly #own: Own;
    readonly #extensions: ReadonlyMap<string, Value>;
    readonly #data: Data | undefined;

    /** @throws {@link CloudEventError}, which names the attribute that is off its rule */
    constructor(parts: EventParts) {
        const { datacontenttype, dataschema, subject, time, data } = parts;
        this.#own = {
            id: written('id', parts.id),
            source: ruled('source', parts.source, isUriReference, 'uri'),
            type: written('type', parts.type),
            ...(datacontenttype !== undefined && {
                datacontenttype: ruled(
                    'datacontenttype',
                    datacontenttype,
                    isMediaType,
                    'media_type',
                ),
            }),
            ...(dataschema !== undefined && {
                dataschema: ruled('dataschema', dataschema, isAbsolute, 'uri'),
            }),
            ...(subject !== undefined && { subject: written('subject', subject) }),
            ...(time !== undefined && { time: ruled('time', time, isDateTime, 'time') }),
        };
        // The first that is off its rule is told of by its name's order.
        const given = Object.entries(parts.extensions ?? {}).toSorted(([one], [other]) =>
            byBytes(one, other),
        );
        this.#extensions = new Map(
            given.map(([name, value]): [string, Value] => {
                named(name);
                if (TAKEN.has(name)) {
                    throw new CloudEventError('name', name);
                }
                return [name, held(name, value)];
            }),
        );
        // A text is never taken for the value of JSON it writes, or the other way about.
        if (
            data !== undefined &&
            data.kind !== 'bytes' &&
            (data.kind === 'json') !== isJson(datacontenttype)
        ) {
            throw new CloudEventError('data', 'data');
        }
        this.#data = data;
    }

    /** What tells it from every other event of its source. */
    get id(): string {
        return this.#own.id;
    }

    /** Where it happened: a reference to a URI. */
    get source(): string {
        return this.#own.source;
    }

    /** What happened. */
    get type(): string {
        return this.#own.type;
    }

    /**
     * The media type of its data, where it says one. An event read from JSON that says none has
     * data of `application/json`.
     */
    get datacontenttype(): string | undefined {
        return this.#own.datacontenttype;
    }

    /** The schema its data is as. */
    get dataschema(): string | undefined {
        return this.#own.dataschema;
    }

    /** The thing of its source it is about. */
    get subject(): string | undefined {
        return this.#own.subject;
    }

    /** When it happened, as RFC 3339 writes it and as its producer wrote it. */
    get time(): string | undefined {
        return this.#own.time;
    }

    /** The extension `name`. */
    extension(name: string): Value | undefined {
        return this.#extensions.get(name);
    }

    /** Every extension, in the order of its names, one nobody here knows among them. */
    extensions(): (readonly [string, Value])[] {
        return [...this.#extensions];
    }

    /** Its data, where it has any. */
    data(): Data | undefined {
        return this.#data;
    }

    /** What it is made of, for one like it to be made of. */
    parts(): EventParts {
        return {
            ...this.#own,
            extensions: Object.fromEntries(this.#extensions),
            data: this.#data,
        };
    }

    /**
     * The same event, carrying the context of the span it was made in, as the distributed tracing
     * extension of CloudEvents has it: a `traceparent`, and a `tracestate` where the context holds
     * one, each in place of any it carried.
     *
     * The extension is of the trace an event started in. A message that carries the event over HTTP
     * has the same headers for its own hop, which are another span's.
     */
    withTrace(context: SpanContext): CloudEvent {
        const extensions = new Map(this.#extensions).set(TRACEPARENT, context.traceparent());
        if (context.state.isEmpty()) {
            extensions.delete(TRACESTATE);
        } else {
            extensions.set(TRACESTATE, context.state.toString());
        }
        return new CloudEvent({ ...this.parts(), extensions: Object.fromEntries(extensions) });
    }

    /**
     * The context of the span it was made in, as the distributed tracing extension carries it.
     * Nothing where it carries none or one that cannot be read, as W3C Trace Context has a service
     * then begin a trace of its own; a `tracestate` that cannot be read is passed over.
     */
    trace(): SpanContext | undefined {
        return SpanContext.received(
            [TRACEPARENT, TRACESTATE].flatMap((name): [string, string][] => {
                const value = this.extension(name);
                return typeof value === 'string' ? [[name, value]] : [];
            }),
        );
    }

    /**
     * @internal Every attribute but the version, in the order a document and a message write them:
     * the specification's own, and then the extensions by name.
     */
    attributes(): (readonly [string, Value])[] {
        const own = OWN.flatMap((name): [string, Value][] => {
            const text = this.#own[name];
            return text === undefined ? [] : [[name, text]];
        });
        return [...own, ...this.#extensions];
    }

    /** Its id and its type, the names of its other attributes, and how much data it has. */
    toJSON(): object {
        return {
            id: this.id,
            type: this.type,
            attributes: this.attributes()
                .map(([name]) => name)
                .filter((name) => name !== 'id' && name !== 'type'),
            data: this.#data?.toJSON(),
        };
    }
}

inspectedAs(CloudEvent, 'CloudEvent', (event) => event.toJSON());

/**
 * The event whose attributes are `attributes`, each by its name, which is held to be one, and whose
 * data `data` reads for the media type it is handed. An attribute is told of in the order of the
 * specification, its type and then its value, so that an event with two faults is refused for the
 * same one in every language.
 */
export function assembled(
    attributes: ReadonlyMap<string, Value>,
    limits: Limits,
    data: (media: string | undefined) => Data | undefined,
): CloudEvent {
    const optional = (name: string): string | undefined => {
        const value = attributes.get(name);
        if (value !== undefined && typeof value !== 'string') {
            throw new CloudEventError('type', name);
        }
        return value;
    };
    const required = (name: string): string => {
        const text = optional(name);
        if (text === undefined) {
            throw new CloudEventError('missing', name);
        }
        return text;
    };
    if (required(SPECVERSION) !== SPEC_VERSION) {
        throw new CloudEventError('spec_version', SPECVERSION);
    }
    let parts: EventParts = {
        id: required('id'),
        source: required('source'),
        type: required('type'),
    };
    for (const name of ['datacontenttype', 'dataschema', 'subject', 'time'] as const) {
        parts = { ...new CloudEvent(parts).parts(), [name]: optional(name) };
    }
    parts = new CloudEvent(parts).parts();
    const extensions = [...attributes].filter(([name]) => !TAKEN.has(name));
    if (extensions.length > limits.mostExtensions()) {
        throw new CloudEventError('too_many_extensions');
    }
    const event = new CloudEvent({ ...parts, extensions: Object.fromEntries(extensions) });
    return new CloudEvent({ ...event.parts(), data: data(event.datacontenttype) });
}

/**
 * Whether data of the media type `media` is a value of JSON, as the JSON format tells it: of any
 * type whose subtype is `json` or ends in `+json`, and where no type is said.
 */
export function isJson(media: string | undefined): boolean {
    if (media === undefined) {
        return true;
    }
    const read = MediaType.parse(media);
    return read?.subtype() === 'json' || read?.suffix() === 'json';
}

/** The text of the attribute `name`, held to hold what a text may and to be what `is` asks. */
function ruled(
    name: string,
    text: string,
    is: (text: string) => boolean,
    kind: 'uri' | 'media_type' | 'time',
): string {
    if (!is(written(name, text))) {
        throw new CloudEventError(kind, name);
    }
    return text;
}

/** Whether `text` is an absolute URI: one with a scheme and no fragment (RFC 3986, section 4.3). */
function isAbsolute(text: string): boolean {
    return isUri(text) && !text.includes('#');
}

/** Whether `text` is a media type a header can carry as it is: in ASCII, no space around it. */
function isMediaType(text: string): boolean {
    return (
        /^[ -~]*$/.test(text) && trimmed(text, ' ') === text && MediaType.parse(text) !== undefined
    );
}
