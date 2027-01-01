// Where a span stands in its trace, read from a request's `traceparent` and `tracestate` and
// written onto the requests it sends on, as W3C Trace Context has it and the Rust crate's
// `trace_context` reads and writes it. The two headers are values of HTTP's, as a cookie or a link
// is: a tracer reads and writes them, and so does a message that carries a trace without making
// one, as a CloudEvent does, which needs no tracer for it.

import { isLowerHex } from '@nightworksio/lunarlight-bytes';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';
import { SecretText, inspectedAs } from '@nightworksio/lunarlight-secret';
import { cut, sameAscii, textOf, trimmed } from '@nightworksio/lunarlight-shared';

import { type HttpRequest, replacing } from './flow.ts';
import * as messages from './messages.ts';
import { SpanId, TraceId } from './trace-id.ts';

/** The header a span's trace and its place in it are carried in. */
export const TRACEPARENT = 'traceparent';

/** The header what the services of a trace keep of their own is carried in. */
export const TRACESTATE = 'tracestate';

/** The most members a `tracestate` holds. */
export const MOST_MEMBERS = 32;

/** The one version of `traceparent` W3C Trace Context writes, which is the one written here. */
const TRACEPARENT_VERSION = '00';

/** The length of a `traceparent` of version `00`, and the least of any version. */
const LENGTH = 55;

/** The longest key of a `tracestate`'s member. */
const MOST_KEY = 256;

/** The longest tenant of a key of the form `tenant@system`. */
const MOST_TENANT = 241;

/** The longest system of a key of the form `tenant@system`. */
const MOST_SYSTEM = 14;

/** The longest value of a `tracestate`'s member. */
const MOST_VALUE = 256;

/** A request's header as a server hands it over: its name, and its value as text or bytes. */
export type ReceivedHeader = readonly [string, string | Uint8Array];

/** Why a `traceparent` was not read, by the name it has in every language. */
export type TraceparentKind =
    'malformed' | 'forbidden_version' | 'trailing' | 'zero_trace_id' | 'zero_parent_id';

const TRACEPARENT_SAID: Readonly<Record<TraceparentKind, () => Message>> = {
    malformed: messages.traceparentMalformed,
    forbidden_version: messages.traceparentForbiddenVersion,
    trailing: messages.traceparentTrailing,
    zero_trace_id: messages.traceparentZeroTraceId,
    zero_parent_id: messages.traceparentZeroParentId,
};

/** Why a `traceparent` was not read. */
export class TraceparentError extends Error implements Says {
    override readonly name = 'TraceparentError';
    /** What it says, in no language. */
    readonly said: Said;
    /** Its kind: what a caller matches on, whatever the message is worded as. */
    readonly kind: TraceparentKind;

    constructor(kind: TraceparentKind) {
        const message = TRACEPARENT_SAID[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
    }
}

/** Why a `tracestate` was not read, by the name it has in every language. */
export type TraceStateKind = 'member' | 'key' | 'value' | 'repeated' | 'too_many';

const TRACESTATE_SAID: Readonly<Record<TraceStateKind, () => Message>> = {
    member: messages.tracestateMember,
    key: messages.tracestateKey,
    value: messages.tracestateValue,
    repeated: messages.tracestateRepeated,
    too_many: messages.tracestateTooMany,
};

/** Why a `tracestate` was not read. */
export class TraceStateError extends Error implements Says {
    override readonly name = 'TraceStateError';
    /** What it says, in no language. */
    readonly said: Said;
    /** Its kind: what a caller matches on, whatever the message is worded as. */
    readonly kind: TraceStateKind;

    constructor(kind: TraceStateKind) {
        const message = TRACESTATE_SAID[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
    }
}

/**
 * What the services of a trace keep of their own, each under a key of its own, as a `tracestate`
 * carries it: the list of members, at most {@link MOST_MEMBERS}, each key once. It shows its keys
 * alone: a value is another service's to show.
 */
export class TraceState {
    #members: readonly (readonly [string, string])[] = [];

    /**
     * The members the `tracestate` headers `values` hold, in their order, the members of each
     * header after those of the one before, as HTTP joins the values of a field sent more than
     * once. The space and the tab around a member are passed over, and so is a member that is
     * nothing else, as W3C Trace Context reads a list.
     *
     * @throws {@link TraceStateError} where a member has no `=`, a key or a value is not of the form
     *     W3C Trace Context writes it in, a key is given twice, or there are more than
     *     {@link MOST_MEMBERS}
     */
    static read(values: Iterable<string>): TraceState {
        const members: (readonly [string, string])[] = [];
        for (const listed of [...values].flatMap((value) => value.split(','))) {
            const member = readMember(listed);
            if (member === undefined) {
                continue;
            }
            if (members.some(([kept]) => kept === member[0])) {
                throw new TraceStateError('repeated');
            }
            if (members.length === MOST_MEMBERS) {
                throw new TraceStateError('too_many');
            }
            members.push(member);
        }
        const state = new TraceState();
        state.#members = members;
        return state;
    }

    /** Each member's key and value, in their order. */
    members(): (readonly [string, string])[] {
        return [...this.#members];
    }

    /** Whether it holds no member. */
    isEmpty(): boolean {
        return this.#members.length === 0;
    }

    /** Its members as a `tracestate` carries them: each `key=value`, with a `,` between them. */
    toString(): string {
        return this.#members.map(([key, value]) => `${key}=${value}`).join(',');
    }

    /** Its keys: a value is another service's to show. */
    toJSON(): string[] {
        return this.#members.map(([key]) => key);
    }
}

/**
 * The key and the value of one member a `tracestate` lists, the space and the tab around it passed
 * over; nothing for a member that is nothing else.
 *
 * @throws {@link TraceStateError} where it has no `=`, or its key or its value is not of the form W3C
 *     Trace Context writes it in
 */
function readMember(listed: string): readonly [string, string] | undefined {
    const member = trimmed(listed, ' \t');
    if (member === '') {
        return undefined;
    }
    const equals = member.indexOf('=');
    if (equals < 0) {
        throw new TraceStateError('member');
    }
    const [key, given] = [member.slice(0, equals), member.slice(equals + 1)];
    if (!isKey(key)) {
        throw new TraceStateError('key');
    }
    if (!isValue(given)) {
        throw new TraceStateError('value');
    }
    return [key, given];
}

inspectedAs(TraceState, 'TraceState', (state) => state.toJSON());

/**
 * Where a span stands: the trace it is a part of, its own id, whether the trace is sampled, and
 * what the services of the trace keep of their own. A context read from a request is remote: its
 * span is another service's, whose child the request's span is.
 */
export class SpanContext {
    /** The id of its trace. */
    readonly traceId: TraceId;
    /** The id of its span. */
    readonly spanId: SpanId;
    /** Whether the trace is sampled: whether its spans are recorded. */
    readonly sampled: boolean;
    /** Whether its span is another service's, read from a request. */
    readonly remote: boolean;
    /** What the services of the trace keep of their own. */
    readonly state: TraceState;

    /**
     * The context of the span `span` of the trace `trace`, sampled where `sampled` says, made here
     * where `remote` is not said, and carrying `state`, none where it is not given.
     */
    constructor(
        trace: TraceId,
        span: SpanId,
        sampled: boolean,
        state: TraceState = new TraceState(),
        remote = false,
    ) {
        this.traceId = trace;
        this.spanId = span;
        this.sampled = sampled;
        this.remote = remote;
        this.state = state;
    }

    /** The same context, carrying `state`. */
    withState(state: TraceState): SpanContext {
        return new SpanContext(this.traceId, this.spanId, this.sampled, state, this.remote);
    }

    /**
     * The context a request was sent with, as its `traceparent` and its `tracestate` say: none
     * where it carries no `traceparent`, carries more than one, or one that cannot be read, as W3C
     * Trace Context has a service then begin a trace of its own. A `tracestate` that cannot be read
     * is passed over, and the trace is carried on without it.
     *
     * `headers` are the request's, each a name and its value, in the order they came; a name is
     * matched in any case, as HTTP's are, and a value of bytes that are no UTF-8 is one that cannot
     * be read.
     */
    static received(headers: Iterable<ReceivedHeader>): SpanContext | undefined {
        const parents: (string | undefined)[] = [];
        const states: (string | undefined)[] = [];
        for (const [name, value] of headers) {
            const read = typeof value === 'string' ? value : textOf(value);
            if (sameAscii(name, TRACEPARENT)) {
                parents.push(read);
            } else if (sameAscii(name, TRACESTATE)) {
                states.push(read);
            }
        }
        const [parent] = parents;
        if (parents.length !== 1 || parent === undefined) {
            return undefined;
        }
        let context: SpanContext;
        try {
            context = readTraceparent(parent);
        } catch {
            return undefined;
        }
        return context.withState(stateOf(states));
    }

    /**
     * Its `traceparent`, of version `00`: its trace, its span, and its flags, of which W3C Trace
     * Context's first level knows the one that says it is sampled.
     */
    traceparent(): string {
        return `${TRACEPARENT_VERSION}-${this.traceId.toString()}-${this.spanId.toString()}-0${this.flags()}`;
    }

    /**
     * The flags its `traceparent` and an OTLP record carry, of which W3C Trace Context's first level
     * knows the lowest bit alone, which says the trace is sampled.
     */
    flags(): number {
        return this.sampled ? 1 : 0;
    }

    /**
     * `request` carrying the context on to the service it is sent to: its `traceparent`, and its
     * `tracestate` where it holds a member, each in place of any the request carried.
     */
    carriedBy(request: HttpRequest): HttpRequest {
        const carried = replacing(request, TRACEPARENT, SecretText.of(this.traceparent()));
        if (this.state.isEmpty()) {
            return carried;
        }
        return replacing(carried, TRACESTATE, SecretText.of(this.state.toString()));
    }

    /** Its ids, whether it is sampled and remote, and its state's keys. */
    toJSON(): object {
        return {
            trace: this.traceId.toString(),
            span: this.spanId.toString(),
            sampled: this.sampled,
            remote: this.remote,
            state: this.state.toJSON(),
        };
    }
}

inspectedAs(SpanContext, 'SpanContext', (context) => context.toJSON());

/** The state `states` hold, every one of them read; none where one is no text or cannot be read. */
function stateOf(states: readonly (string | undefined)[]): TraceState {
    const texts = states.filter((state) => state !== undefined);
    if (texts.length !== states.length) {
        return new TraceState();
    }
    try {
        return TraceState.read(texts);
    } catch {
        return new TraceState();
    }
}

/**
 * The context a `traceparent` carries, remote and with no state: its trace, its parent's span, and
 * whether it is sampled.
 *
 * A version after `00` is read as far as `00` is, and what it writes after that is passed over
 * where it begins with a `-`, as W3C Trace Context has a service read a version it does not know.
 * The space and the tab around it are passed over.
 *
 * @throws {@link TraceparentError} where it is not of the form W3C Trace Context writes it in, is
 *     of the version `ff`, which none is, is of the version `00` with more after its flags, or names
 *     a trace or a parent that is all zero
 */
export function readTraceparent(text: string): SpanContext {
    const read = trimmed(text, ' \t');
    const field = (from: number, to: number): string => {
        const digits = read.slice(from, to);
        if (digits.length !== to - from || !isLowerHex(digits)) {
            throw new TraceparentError('malformed');
        }
        return digits;
    };
    const [version, trace, parent, flags] = [
        field(0, 2),
        field(3, 35),
        field(36, 52),
        field(53, 55),
    ];
    if ([2, 35, 52].some((place) => read[place] !== '-')) {
        throw new TraceparentError('malformed');
    }
    if (version === 'ff') {
        throw new TraceparentError('forbidden_version');
    }
    if (read.length > LENGTH) {
        if (version === TRACEPARENT_VERSION) {
            throw new TraceparentError('trailing');
        }
        if (read[LENGTH] !== '-') {
            throw new TraceparentError('malformed');
        }
    }
    const traceId = TraceId.fromHex(trace);
    if (traceId === undefined) {
        throw new TraceparentError('zero_trace_id');
    }
    const parentId = SpanId.fromHex(parent);
    if (parentId === undefined) {
        throw new TraceparentError('zero_parent_id');
    }
    // Of the flags, the first level knows the lowest bit alone, which says the trace is sampled.
    const sampled = (Number.parseInt(flags, 16) & 1) === 1;
    return new SpanContext(traceId, parentId, sampled, new TraceState(), true);
}

/**
 * Whether `key` is a key of a `tracestate`'s member: a simple key, a lower-case letter and up to
 * 255 more of the key's characters, or a tenant's key, `tenant@system`, its tenant a lower-case
 * letter or a digit and up to 240 more, its system a lower-case letter and up to 13 more.
 */
function isKey(key: string): boolean {
    const tenanted = cut(key, '@');
    if (tenanted === undefined) {
        return isPart(key, MOST_KEY, false);
    }
    const [tenant, system] = tenanted;
    return isPart(tenant, MOST_TENANT, true) && isPart(system, MOST_SYSTEM, false);
}

/**
 * Whether `part` is of at most `most` of a key's characters, a lower-case letter first, or a digit
 * where `digitFirst` allows one: the letters and the digits, `_`, `-`, `*` and `/`.
 */
function isPart(part: string, most: number, digitFirst: boolean): boolean {
    const first = digitFirst ? /^[a-z0-9]/u : /^[a-z]/u;
    return first.test(part) && part.length <= most && /^[a-z0-9_\-*/]*$/u.test(part);
}

/**
 * Whether `value` is a value of a `tracestate`'s member: one to 256 printable characters of ASCII
 * but `,` and `=`, the last of which is no space.
 */
function isValue(value: string): boolean {
    return value.length <= MOST_VALUE && /^[ -+\--<>-~]*[!-+\--<>-~]$/u.test(value);
}
