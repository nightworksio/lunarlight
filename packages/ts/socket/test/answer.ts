// What this package answers for a vector of `vectors/socket/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes them: each case of frames fed whole, a byte at a time and cut
// in two at each of its first 256 bytes, every way giving the one answer; and each frame of a text, a binary message
// or a ping written, then read back as the other side reads it.

import { hex } from '@nightworksio/lunarlight-encoding';
import { Bound, Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, hexBytes, list, number, sorted, text } from '../../tools/vectors.ts';
import {
    type Arrived,
    Dial,
    type FrameError,
    Frames,
    Handshake,
    MESSAGE,
    type Opcode,
    closing,
    frame,
    sendable,
    unmasked,
} from '../src/index.ts';

/** The places a case of frames is cut in two at: each of its first bytes, as many as this. */
const CUT = 256;

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'frames':
            return read(rest);
        case 'write':
            return write(rest);
        case 'close':
            return close(rest);
        case 'place':
            return place(rest);
        case 'at-web':
            return atWeb(rest);
        case 'dial':
            return dial(rest);
        case 'handshake':
            return handshake(rest);
        case 'unchosen':
            return unchosen(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** What arrived, in the vectors' shape. */
function arrival(arrived: Arrived): unknown {
    switch (arrived.kind) {
        case 'text':
            return { text: arrived.text };
        case 'binary':
            return { binary: hex(arrived.bytes) };
        case 'ping':
            return { ping: hex(arrived.bytes) };
        case 'pong':
            return { pong: null };
        case 'close':
            return { close: arrived.code ?? null };
    }
}

/** What `chunks` read as, fed one after another. */
function fed(side: string, most: number, chunks: readonly Uint8Array[]): unknown {
    const frames = side === 'client' ? Frames.fromClient(most) : new Frames(most);
    const arrived: Arrived[] = [];
    let fault: unknown = null;
    try {
        for (const chunk of chunks) {
            frames.feed(chunk, arrived);
        }
    } catch (error) {
        const refused = error as FrameError;
        fault = { kind: refused.kind, code: refused.code, why: refused.why ?? null };
    }
    return { arrived: arrived.map(arrival), fault };
}

function read(input: Fields): unknown {
    const { side, hex: written, most } = fields(input, ['side', 'hex', 'most']);
    if (side !== 'server' && side !== 'client') {
        throw new TypeError(`no side ${String(side)}`);
    }
    const bytes = hexBytes(written);
    const bound = most === undefined ? MESSAGE : number(most);
    const whole = fed(side, bound, [bytes]);
    const splits: Uint8Array[][] = [Array.from(bytes, (byte) => Uint8Array.of(byte))];
    for (let place = 0; place <= Math.min(bytes.length, CUT); place++) {
        splits.push([bytes.subarray(0, place), bytes.subarray(place)]);
    }
    for (const chunks of splits) {
        if (sorted(fed(side, bound, chunks)) !== sorted(whole)) {
            throw new Error(`fed as ${String(chunks.length)} chunks`);
        }
    }
    return whole;
}

function write(input: Fields): unknown {
    const { opcode, payload, key } = fields(input, ['opcode', 'payload', 'key']);
    const op = text(opcode) as Opcode;
    const bytes = hexBytes(payload);
    const keyed = key === null ? undefined : hexBytes(key);
    const written = keyed === undefined ? unmasked(op, bytes) : frame(op, bytes, keyed);
    if (written === undefined) {
        throw Object.assign(new Error('control_too_long'), { kind: 'control_too_long' });
    }
    const expected =
        op === 'text'
            ? { text: new TextDecoder().decode(bytes) }
            : op === 'binary'
              ? { binary: hex(bytes) }
              : op === 'ping'
                ? { ping: hex(bytes) }
                : undefined;
    const back = fed(keyed === undefined ? 'server' : 'client', MESSAGE, [written]);
    if (expected !== undefined && sorted(back) !== sorted({ arrived: [expected], fault: null })) {
        throw new Error('read back as another');
    }
    return hex(written);
}

function close(input: Fields): unknown {
    const code = number(fields(input, ['code'])['code']);
    return { sendable: sendable(code), payload: hex(closing(code)) };
}

function place(input: Fields): unknown {
    const handshake = new Handshake(text(fields(input, ['url'])['url']));
    const at = handshake.place();
    return {
        secured: at.secured,
        host: at.host,
        port: at.port,
        authority: at.authority,
        target: at.target(),
        web: handshake.web().expose(),
    };
}

function atWeb(input: Fields): unknown {
    const { url, web } = fields(input, ['url', 'web']);
    return new Handshake(text(url)).atWeb(text(web)).url.expose();
}

function dial(input: Fields): unknown {
    const { host, port, tls, writes, cleartext } = fields(input, [
        'host',
        'port',
        'tls',
        'writes',
        'cleartext',
    ]);
    const made =
        tls === true ? Dial.tls(text(host), number(port)) : Dial.plain(text(host), number(port));
    const allowed = cleartext === true ? made.cleartextAllowed() : made;
    const refused = list(writes)
        .map(written)
        .reduce((dial, secret) => dial.writing(secret), allowed)
        .misdirects();
    const misdirects =
        refused === undefined
            ? null
            : {
                  kind: refused.kind,
                  secret: refused.secretName ?? null,
                  host: refused.host ?? null,
              };
    return {
        host: made.host,
        port: made.port,
        address: made.address?.toString() ?? null,
        secured: made.opensSecured,
        place: made.place(),
        ...(writes === undefined ? {} : { misdirects }),
    };
}

/** A bound secret a dial's protocol writes: `{ name, hosts, plain }`. */
function written(given: unknown): Secret {
    const { name, hosts, plain } = fields(given, ['name', 'hosts', 'plain']);
    const bound = Bound.of(list(hosts).map(text));
    const secret = new Secret('tok-4f9a', text(name));
    return secret.boundTo(plain === true ? bound.overPlain() : bound);
}

/**
 * `value`, a secret where `secret` says so, bound to the hosts `bound` names where it names any or
 * none: a plain text is bound to nothing.
 */
function held(value: unknown, secret: unknown, bound: unknown): SecretText {
    if (secret !== true) {
        if (bound !== undefined) {
            throw new TypeError('what is no secret is bound to no host');
        }
        return SecretText.of(text(value));
    }
    const made = new Secret(text(value));
    return SecretText.of(bound === undefined ? made : made.onlyTo(list(bound).map(text)));
}

function handshake(input: Fields): unknown {
    const given = fields(input, [
        'url',
        'url_secret',
        'url_bound',
        'headers',
        'protocols',
        'cleartext',
    ]);
    let made = new Handshake(held(given['url'], given['url_secret'], given['url_bound']));
    for (const header of list(given['headers'])) {
        const { name, value, secret, bound } = fields(header, ['name', 'value', 'secret', 'bound']);
        made = made.header(text(name), held(value, secret, bound));
    }
    for (const protocol of list(given['protocols'])) {
        made = made.protocol(text(protocol));
    }
    if (given['cleartext'] === true) {
        made = made.cleartextAllowed();
    }
    return {
        secured: made.secured(),
        holds_secret: made.holdsSecret(),
        exposes_secret: made.exposesSecret(),
        unsendable: made.unsendable() ?? null,
    };
}

function unchosen(input: Fields): unknown {
    const { offered, chosen } = fields(input, ['offered', 'chosen']);
    let made = new Handshake('wss://example.com/');
    for (const protocol of list(offered)) {
        made = made.protocol(text(protocol));
    }
    return made.unchosen(list(chosen).map(text)) ?? null;
}
