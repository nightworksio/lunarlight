// HTTP message signatures, as RFC 9421 makes them, read, demanded of and written as
// `lunarlight-signature`'s `message` does, for a request: the components a signature covers, the
// signature base it is made over, and the `Signature-Input` and `Signature` fields it travels in.
//
// Every component RFC 9421 derives from a request is read, and a field, a dictionary's member
// (`;key`) and a field's lines as bytes (`;bs`); `@query-param`, `@request-target` and the `sf`
// and `tr` parameters are refused as not derived, as the crate refuses them, so a signature over
// them is never checked over the wrong bytes. A request has no status and answers no request, so
// `@status` and `;req` are a component it lacks.

import {
    type Bytes,
    EARLIEST_TIMESTAMP,
    LATEST_TIMESTAMP,
    longerThan,
    lower,
    trimmed,
    trimmedEnd,
    utf8,
    itemAt,
} from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';
import {
    type Bare,
    type Dictionary,
    type InnerList,
    type Item,
    type Member,
    type Parameters,
    type Headers,
    dictionary,
    headerValues,
    split,
} from '@nightworksio/lunarlight-http';
import { Url, isSpecial } from '@nightworksio/lunarlight-url';

import { type Target, unfolded } from './cavage.ts';
import { ActivityPubError } from './error.ts';
import * as messages from './signature.ts';

/** The field naming what a signature covers. */
export const SIGNATURE_INPUT = 'signature-input';

/** The field carrying the signature. */
const SIGNATURE = 'signature';

/** A key of a dictionary or a parameter, as a structured field writes one. */
const KEY = /^[a-z*][a-z0-9_\-.*]*$/;

/** The components a request's method and target hold, each named by a word after `@`. */
const DERIVED: ReadonlySet<string> = new Set([
    '@method',
    '@target-uri',
    '@authority',
    '@scheme',
    '@path',
    '@query',
    '@status',
]);

/**
 * One part of a request a signature covers: its name, with the dictionary member `key` it asks
 * for, whether it asks for each line as bytes, and whether it is a part of the request a response
 * answers.
 */
export interface Component {
    readonly name: string;
    readonly key?: string | undefined;
    readonly bytes?: boolean;
    readonly requested?: boolean;
}

/** The same component, written one way: what tells two apart. */
function same(one: Component, other: Component): boolean {
    return (
        one.name === other.name &&
        one.key === other.key &&
        (one.bytes ?? false) === (other.bytes ?? false) &&
        (one.requested ?? false) === (other.requested ?? false)
    );
}

/** The refusal of a signature whose base cannot be made, for `kind`, as the crate says it. */
function unbased(
    kind: 'missing' | 'broken' | 'not_a_dictionary' | 'repeated',
    component: string,
): ActivityPubError {
    const said = {
        missing: messages.baseMissing,
        broken: messages.baseBroken,
        not_a_dictionary: messages.baseNotADictionary,
        repeated: messages.baseRepeated,
    }[kind];
    return ActivityPubError.signature(kind, said(component));
}

/** The refusal of a parameter or a component that a structured field cannot write. */
function unwritable(): ActivityPubError {
    return ActivityPubError.signature('unwritable', messages.baseUnwritable());
}

/**
 * What one signature covers: the components, in order, as each was written, and its parameters,
 * in the order they were written. The order of both is signed.
 */
export class Input {
    readonly components: readonly Component[];
    readonly #identifiers: readonly Item[];
    readonly parameters: Parameters;

    constructor(
        components: readonly Component[],
        parameters: Parameters,
        identifiers?: readonly Item[],
    ) {
        this.components = components;
        this.#identifiers = identifiers ?? components.map(identifierOf);
        this.parameters = parameters;
    }

    /** The input a `Signature-Input` member writes; nothing where an item names a component that is not derived. */
    static fromInnerList(list: InnerList): Input | undefined {
        const components: Component[] = [];
        for (const item of list.items) {
            const component = componentOf(item);
            if (component === undefined) {
                return undefined;
            }
            components.push(component);
        }
        return new Input(components, list.parameters, list.items);
    }

    covers(component: Component): boolean {
        return this.components.some((covered) => same(covered, component));
    }

    /** When the signature was made, in seconds since 1970, where it says. */
    created(): number | undefined {
        return this.#time('created');
    }

    /** When the signature expires, in seconds since 1970, where it says. */
    expires(): number | undefined {
        return this.#time('expires');
    }

    /** The algorithm, as RFC 9421 names it, where it names one. */
    alg(): string | undefined {
        return this.#text('alg');
    }

    /** The key's id, where it names one. */
    keyid(): string | undefined {
        return this.#text('keyid');
    }

    #text(key: string): string | undefined {
        const value = this.parameters.get(key);
        return value?.kind === 'string' ? value.value : undefined;
    }

    #time(key: string): number | undefined {
        const value = this.parameters.get(key);
        return value?.kind === 'integer' && isTime(value.value) ? value.value : undefined;
    }

    /** Whether every parameter RFC 9421 defines is of its type: the times integers that are times, the rest strings. */
    typed(): boolean {
        return [...this.parameters].every(([key, value]) => {
            switch (key) {
                case 'created':
                case 'expires':
                    return value.kind === 'integer' && isTime(value.value);
                case 'nonce':
                case 'alg':
                case 'keyid':
                case 'tag':
                    return value.kind === 'string';
                default:
                    return true;
            }
        });
    }

    /** The value of the base's last line, `@signature-params`: the components and the parameters as an inner list. */
    params(): string {
        return writeInnerList({ items: this.#identifiers, parameters: this.parameters });
    }

    /** The signature base of `request`: a line for each component, and the parameters last. */
    base(request: Target): string {
        const seen: Component[] = [];
        for (const component of this.components) {
            if (seen.some((one) => same(one, component))) {
                throw unbased('repeated', component.name);
            }
            seen.push(component);
        }
        const lines = this.components.map((component, at) => {
            const identifier = itemAt(this.#identifiers, at);
            return `${writeItem(identifier)}: ${valueOf(component, request)}`;
        });
        lines.push(`"@signature-params": ${this.params()}`);
        return lines.join('\n');
    }

    /** The two fields `signature`, made over this input, travels in under `label`. */
    fields(label: string, signature: Bytes): [string, string] {
        if (!KEY.test(label)) {
            throw unwritable();
        }
        return [`${label}=${this.params()}`, `${label}=:${base64(signature)}:`];
    }
}

/** Whether `seconds` since 1970 is a time a moment holds, as the crate holds one. */
function isTime(seconds: number): boolean {
    return seconds >= EARLIEST_TIMESTAMP && seconds <= LATEST_TIMESTAMP;
}

/** `component` as an item of a signature's input: its name, with `;key`, `;bs` and `;req` where they apply, in that order. */
function identifierOf(component: Component): Item {
    const parameters = new Map<string, Bare>();
    if (component.key !== undefined) {
        parameters.set('key', { kind: 'string', value: component.key });
    }
    if (component.bytes === true) {
        parameters.set('bs', { kind: 'boolean', value: true });
    }
    if (component.requested === true) {
        parameters.set('req', { kind: 'boolean', value: true });
    }
    return { bare: { kind: 'string', value: component.name }, parameters };
}

/** What the parameters of an item that names a component ask of it. */
interface Asked {
    readonly key: string | undefined;
    readonly bytes: boolean;
    readonly requested: boolean;
}

/** What the parameters of `item` ask: nothing where one is a parameter RFC 9421 reads none of here. */
function askedBy(item: Item): Asked | undefined {
    let key: string | undefined;
    let bytes = false;
    let requested = false;
    for (const [parameter, value] of item.parameters) {
        if (parameter === 'key' && value.kind === 'string') {
            key = value.value;
        } else if (parameter === 'bs' && value.kind === 'boolean' && value.value) {
            bytes = true;
        } else if (parameter === 'req' && value.kind === 'boolean' && value.value) {
            requested = true;
        } else {
            return undefined;
        }
    }
    return { key, bytes, requested };
}

/** The component an item names: nothing for a name RFC 9421 derives no value of, or a parameter it does not read. */
function componentOf(item: Item): Component | undefined {
    const { bare } = item;
    if (bare.kind !== 'string') {
        return undefined;
    }
    const asked = askedBy(item);
    if (asked === undefined) {
        return undefined;
    }
    const { key, bytes, requested } = asked;
    const name = bare.value;
    const derived = name.startsWith('@');
    if (derived ? !DERIVED.has(name) : !/^[a-z0-9!#$%&'*+\-.^_`|~]+$/.test(name)) {
        return undefined;
    }
    // A key and bytes are of a field alone, and never both.
    if ((key !== undefined || bytes) && (derived || (key !== undefined && bytes))) {
        return undefined;
    }
    // Only a response has a status, so none is the request's.
    if (name === '@status' && requested) {
        return undefined;
    }
    return { name, key, bytes, requested };
}

/** The value of `component` in `request`, as a signature's base holds it. */
function valueOf(component: Component, request: Target): string {
    if (component.requested === true || component.name === '@status') {
        throw unbased('missing', component.name);
    }
    let value: string;
    if (component.name.startsWith('@')) {
        value = derivedOf(component.name, request);
    } else if (component.key !== undefined) {
        value = memberOf(component.name, component.key, request.headers);
    } else if (component.bytes === true) {
        value = linesOf(component.name, request.headers);
    } else {
        value = combined(request.headers, component.name) ?? missing(component.name);
    }
    if (/[\r\n]/.test(value)) {
        throw unbased('broken', component.name);
    }
    return value;
}

function missing(name: string): never {
    throw unbased('missing', name);
}

/** The value a component of a request's method and target holds. */
function derivedOf(name: string, request: Target): string {
    if (name === '@method') {
        return request.method;
    }
    const target = targetOf(request.target);
    switch (name) {
        case '@target-uri': {
            const query = target.query === undefined ? '' : `?${target.query}`;
            return `${target.scheme}://${target.authority}${target.path}${query}`;
        }
        case '@authority':
            return target.authority;
        case '@scheme':
            return target.scheme;
        case '@path':
            return target.path;
        default:
            return `?${target.query ?? ''}`;
    }
}

/** A target URI, split, with its scheme, host and port normalised as RFC 9421 asks. */
interface Split {
    readonly scheme: string;
    readonly authority: string;
    readonly path: string;
    readonly query: string | undefined;
}

/**
 * `uri` split, where it is an absolute URI with an authority that names a host, read as the URL
 * Standard reads one, and no user information: a credential has no place in a signature base.
 */
function targetOf(uri: string): Split {
    const parts = split(uri);
    const { scheme, authority } = parts;
    if (
        scheme === undefined ||
        authority === undefined ||
        !/^[a-zA-Z][a-zA-Z0-9+\-.]*$/.test(scheme) ||
        authority.includes('@')
    ) {
        throw ActivityPubError.signature('target', messages.target());
    }
    const lowered = lower(scheme);
    return {
        scheme: lowered,
        authority: authorityOf(lowered, authority),
        path: parts.path === '' ? '/' : parts.path,
        query: parts.query,
    };
}

/**
 * `authority`'s host and port as the URL Standard reads and writes them, without a port that is the
 * scheme's default: a domain in lower case and a port as a number. The host of a scheme that is not
 * special is opaque, kept as it is written but in lower case, as RFC 9421 asks of a host.
 */
function authorityOf(scheme: string, authority: string): string {
    // The platform drops a tab or a line break anywhere in a URL, where the host parser refuses one.
    let url: Url | undefined;
    if (!/[\t\n\r]/.test(authority)) {
        try {
            url = Url.parse(`${scheme}://${authority}/`);
        } catch {
            // `Url.parse` throws a `UrlError` alone, for what is no URL, and then there is none.
        }
    }
    const host = url?.hostStr();
    // A `\` ends a special URL's host as a `/` does, so a host that holds one leaves a path behind.
    if (url === undefined || host === undefined || host === '' || url.path() !== '/') {
        throw ActivityPubError.signature('target', messages.target());
    }
    const port = url.port();
    const named = isSpecial(scheme) ? host : lower(host);
    return port === undefined ? named : `${named}:${port}`;
}

/** The member `key` of the dictionary field `name`, written again as it was read. */
function memberOf(name: string, key: string, headers: Headers): string {
    const joined = combined(headers, name) ?? missing(name);
    let read: Dictionary;
    try {
        read = dictionary(joined);
    } catch {
        // A dictionary is read whole or refused with a `StructuredError`, and nothing else.
        throw unbased('not_a_dictionary', name);
    }
    return writeMember(read.get(key) ?? missing(name));
}

/** Every line of the field `name`, trimmed and written as a byte sequence, joined by `, `. */
function linesOf(name: string, headers: Headers): string {
    const values = headerValues(headers, name);
    if (values.length === 0) {
        return missing(name);
    }
    return values.map((value) => `:${base64(utf8(trimmed(value, ' \t')))}:`).join(', ');
}

/**
 * The value of the field `name` as a signature covers it: every line of it, each trimmed and with
 * its folded lines made one, joined by `, `; nothing where it was not sent.
 */
export function combined(headers: Headers, name: string): string | undefined {
    const values = headerValues(headers, name).map((value) => unfolded(trimmed(value, ' \t')));
    return values.length === 0 ? undefined : values.join(', ');
}

/** The greatest integer a structured field holds, either side of zero. */
const MOST_INTEGER = 999_999_999_999_999;

/** `bare` as a structured field writes it. */
function writeBare(bare: Bare): string {
    switch (bare.kind) {
        case 'integer':
            return writeInteger(bare.value);
        case 'decimal': {
            const sign = bare.thousandths < 0 ? '-' : '';
            const magnitude = Math.abs(bare.thousandths);
            const fraction = trimmedEnd(String(magnitude % 1000).padStart(3, '0'), '0') || '0';
            return `${sign}${Math.floor(magnitude / 1000)}.${fraction}`;
        }
        case 'string': {
            if (!/^[ -~]*$/.test(bare.value)) {
                throw unwritable();
            }
            const escaped = bare.value.replaceAll(/["\\]/g, String.raw`\$&`);
            return `"${escaped}"`;
        }
        case 'token':
            if (!/^[a-zA-Z*][a-zA-Z0-9!#$%&'*+\-.^_`|~:/]*$/.test(bare.value)) {
                throw unwritable();
            }
            return bare.value;
        case 'bytes':
            return `:${base64(bare.value)}:`;
        case 'boolean':
            return bare.value ? '?1' : '?0';
        case 'date':
            return `@${writeInteger(bare.value)}`;
        case 'display': {
            let written = '';
            for (const byte of utf8(bare.value)) {
                written +=
                    byte === 0x25 || byte === 0x22 || byte < 0x20 || byte > 0x7e
                        ? `%${byte.toString(16).padStart(2, '0')}`
                        : String.fromCodePoint(byte);
            }
            return `%"${written}"`;
        }
    }
}

function writeInteger(value: number): string {
    if (Math.abs(value) > MOST_INTEGER) {
        throw unwritable();
    }
    return String(value);
}

/** Each parameter as `;key`, and `=value` but where the value is `?1`. */
function writeParameters(parameters: Parameters): string {
    let written = '';
    for (const [key, value] of parameters) {
        if (!KEY.test(key)) {
            throw unwritable();
        }
        written +=
            value.kind === 'boolean' && value.value ? `;${key}` : `;${key}=${writeBare(value)}`;
    }
    return written;
}

function writeItem(item: Item): string {
    return writeBare(item.bare) + writeParameters(item.parameters);
}

function writeInnerList(list: InnerList): string {
    return `(${list.items.map(writeItem).join(' ')})${writeParameters(list.parameters)}`;
}

function writeMember(member: Member): string {
    return 'items' in member ? writeInnerList(member) : writeItem(member);
}

/** The value of the field `name` in `headers`, every line joined, read as a dictionary where it holds at most `most` bytes. */
function fieldDictionary(headers: Headers, name: string, most: number): Dictionary {
    const joined = headerValues(headers, name).join(', ');
    if (longerThan(joined, most)) {
        throw ActivityPubError.signature('too_long', messages.shownTooLong(name, most));
    }
    if (joined === '') {
        throw ActivityPubError.signature('unsigned', messages.shownUnsigned());
    }
    try {
        return dictionary(joined);
    } catch {
        // A dictionary is read whole or refused with a `StructuredError`, and nothing else.
        throw ActivityPubError.signature('malformed', messages.shownMalformed(name));
    }
}

/**
 * The label of the first signature the `Signature-Input` of `headers` names, all its lines joined,
 * where they hold at most `most` bytes and are a dictionary.
 */
export function firstLabel(headers: Headers, most: number): string | undefined {
    const joined = headerValues(headers, SIGNATURE_INPUT).join(', ');
    if (longerThan(joined, most)) {
        return undefined;
    }
    let read: Dictionary;
    try {
        read = dictionary(joined);
    } catch {
        // A dictionary is read whole or refused with a `StructuredError`, and nothing else.
        return undefined;
    }
    for (const [label, member] of read) {
        if ('items' in member) {
            return label;
        }
    }
    return undefined;
}

/** What a receiver demands of a signature. */
export interface Demands {
    /** The components it must cover. */
    readonly components: readonly Component[];
    /** Whether it must say when it was made. */
    readonly created: boolean;
    /** Whether it must say when it expires. */
    readonly expires: boolean;
    /** How far the sender's clock and the receiver's may differ, in seconds. */
    readonly skew: number;
}

/** A signature a request carries: its label, what it covers, and its bytes. */
export class Presented {
    readonly label: string;
    readonly input: Input;
    readonly signature: Bytes;

    constructor(label: string, input: Input, signature: Bytes) {
        this.label = label;
        this.input = input;
        this.signature = signature;
    }

    /** The id of the key it names, where it names one. */
    get keyId(): string | undefined {
        return this.input.keyid();
    }

    /**
     * The signature under `label` among those `headers` carry, each field read within `most` bytes:
     * under no label there is none.
     */
    static find(headers: Headers, label: string | undefined, most: number): Presented {
        const inputs = fieldDictionary(headers, SIGNATURE_INPUT, most);
        const member = label === undefined ? undefined : inputs.get(label);
        if (label === undefined || member === undefined || !('items' in member)) {
            throw ActivityPubError.signature('unsigned', messages.shownUnsigned());
        }
        const input = Input.fromInnerList(member);
        if (input === undefined) {
            throw ActivityPubError.signature('component', messages.shownComponent());
        }
        if (!input.typed()) {
            throw ActivityPubError.signature('parameter', messages.shownParameter());
        }
        const held = fieldDictionary(headers, SIGNATURE, most).get(label);
        const bare = held === undefined || 'items' in held ? undefined : held.bare;
        if (bare?.kind !== 'bytes') {
            throw ActivityPubError.signature('no_signature', messages.shownNoSignature());
        }
        return new Presented(label, input, Uint8Array.from(bare.value));
    }

    /** The signature base of `request` it must be the signature of. */
    base(request: Target): string {
        return this.input.base(request);
    }

    /**
     * Nothing where it meets `demands` at `now`, in seconds since 1970: it covers every component
     * they name, says what they ask for, was not made later than now and has not expired, within
     * the skew. The first demand it fails is thrown.
     */
    meets(demands: Demands, now: number): void {
        const left = demands.components.find((component) => !this.input.covers(component));
        if (left !== undefined) {
            throw ActivityPubError.signature('uncovered', messages.refusedUncovered(left.name));
        }
        const created = this.input.created();
        const expires = this.input.expires();
        if (demands.created && created === undefined) {
            throw ActivityPubError.signature('undated', messages.shownUndated());
        }
        if (demands.expires && expires === undefined) {
            throw ActivityPubError.signature('unexpiring', messages.shownUnexpiring());
        }
        if (created !== undefined && created > now + demands.skew) {
            throw ActivityPubError.signature('early', messages.refusedEarly());
        }
        if (expires !== undefined && expires < now - demands.skew) {
            throw ActivityPubError.signature('expired', messages.refusedExpired());
        }
    }
}
