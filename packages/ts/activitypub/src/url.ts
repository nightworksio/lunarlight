// URLs and host names, read as the WHATWG URL parser reads them, without its tables of Unicode.
//
// An id is taken only where it is written exactly as the parser writes it back, so it is held
// here to that writing: each part holds only the characters the parser leaves as they are. A
// host is ASCII. Its labels in IDNA's ASCII form are read as Punycode, and their Unicode is not
// held to the tables of UTS 46, which the Rust crate's parser reads them with.

import { lower } from '@nightworksio/lunarlight-bytes';

/** An id, split: its scheme, its host and its port where it names one. */
export interface Split {
    readonly scheme: string;
    readonly host: string;
    readonly port: string | undefined;
}

// What the parser leaves as it is in each part: printable ASCII but for these.
const PATH = /^[^\x00-\x20\x7f-\uffff"#<>?^`{}\\]*$/;
const QUERY = /^[^\x00-\x20\x7f-\uffff"#<>']*$/;
const FRAGMENT = /^[^\x00-\x20\x7f-\uffff"<>`]*$/;
// What a label of a host holds as the parser writes it: no capital, and nothing the parser
// refuses in a host.
const LABEL = /^[^\x00-\x20\x7f-\uffff%#/:<>?@[\\\]^|A-Z]+$/;
const DOTS = new Set(['.', '%2e', '..', '.%2e', '%2e.', '%2e%2e']);
const PORT = /^(?:0|[1-9]\d{0,4})$/;
const DEFAULT_PORTS: Readonly<Record<string, string>> = { http: '80', https: '443' };

/**
 * `id` split, where it is an `https:` URL, or an `http:` one where `http` is taken, naming a host
 * name and, where `ports` are taken, a port, with no user and no password, written exactly as the
 * URL parser writes it.
 */
export function canonical(id: string, http: boolean, ports: boolean): Split | undefined {
    const scheme = id.startsWith('https://') ? 'https' : id.startsWith('http://') ? 'http' : '';
    if (scheme === '' || (scheme === 'http' && !http)) {
        return undefined;
    }
    const rest = id.slice(scheme.length + 3);
    const end = rest.search(/[/?#\\]/);
    if (end < 0 || rest[end] !== '/') {
        return undefined;
    }
    const [host = '', port, ...more] = rest.slice(0, end).split(':');
    const tail = rest.slice(end);
    const hash = tail.indexOf('#');
    const beforeHash = hash < 0 ? tail : tail.slice(0, hash);
    const ask = beforeHash.indexOf('?');
    const path = ask < 0 ? beforeHash : beforeHash.slice(0, ask);
    const sound =
        more.length === 0 &&
        (port === undefined ||
            (ports &&
                PORT.test(port) &&
                Number(port) <= 65_535 &&
                port !== DEFAULT_PORTS[scheme])) &&
        name(host) &&
        PATH.test(path) &&
        !path.split('/').some((segment) => DOTS.has(lower(segment))) &&
        QUERY.test(ask < 0 ? '' : beforeHash.slice(ask + 1)) &&
        FRAGMENT.test(hash < 0 ? '' : tail.slice(hash + 1));
    return sound ? { scheme, host, port } : undefined;
}

/** Whether `host` is a host name the parser writes as it is: no label empty, and no number. */
function name(host: string): boolean {
    const labels = host.split('.');
    return labels.every(label) && !numeric(labels.at(-1) ?? '');
}

function label(written: string): boolean {
    return LABEL.test(written) && (!written.startsWith('xn--') || punycode(written));
}

/** Whether the last label of a host is a number, which the parser reads as an IPv4 address. */
function numeric(last: string): boolean {
    return /^(?:\d+|0[xX][0-9a-fA-F]*)$/.test(last);
}

/** Whether the label `written` in IDNA's ASCII form is Punycode that names a label beyond ASCII. */
function punycode(written: string): boolean {
    const decoded = written.endsWith('-') ? undefined : decode(written.slice(4));
    return decoded?.some((code) => code > 0x7f) === true;
}

const BASE = 36;
const T_MIN = 1;
const T_MAX = 26;
const SKEW = 38;
const DAMP = 700;

/** The code points the Punycode `text` (RFC 3492) decodes to, or nothing where it decodes to none. */
export function decode(text: string): number[] | undefined {
    const at = text.lastIndexOf('-');
    const output = Array.from(at < 0 ? '' : text.slice(0, at), (character) =>
        character.charCodeAt(0),
    );
    if (output.some((code) => code > 0x7f)) {
        return undefined;
    }
    let n = 0x80;
    let i = 0;
    let bias = 72;
    let index = at < 0 ? 0 : at + 1;
    while (index < text.length) {
        const old = i;
        let weight = 1;
        for (let k = BASE; ; k += BASE) {
            const digit = digitOf(text.charCodeAt(index));
            index += 1;
            if (digit === undefined) {
                return undefined;
            }
            i += digit * weight;
            const t = k <= bias ? T_MIN : k >= bias + T_MAX ? T_MAX : k - bias;
            if (digit < t) {
                break;
            }
            weight *= BASE - t;
            if (i > 0x7fff_ffff || weight > 0x7fff_ffff) {
                return undefined;
            }
        }
        const length = output.length + 1;
        bias = adapt(i - old, length, old === 0);
        n += Math.floor(i / length);
        i %= length;
        if (n > 0x10_ffff || (n >= 0xd800 && n < 0xe000)) {
            return undefined;
        }
        output.splice(i, 0, n);
        i += 1;
    }
    return output;
}

/** The value of a Punycode digit, or nothing where it is none. */
function digitOf(code: number): number | undefined {
    if (code >= 0x61 && code <= 0x7a) {
        return code - 0x61;
    }
    if (code >= 0x30 && code <= 0x39) {
        return code - 0x30 + 26;
    }
    return undefined;
}

function adapt(delta: number, length: number, first: boolean): number {
    let scaled = first ? Math.floor(delta / DAMP) : delta >> 1;
    scaled += Math.floor(scaled / length);
    let k = 0;
    while (scaled > ((BASE - T_MIN) * T_MAX) >> 1) {
        scaled = Math.floor(scaled / (BASE - T_MIN));
        k += BASE;
    }
    return k + Math.floor(((BASE - T_MIN + 1) * scaled) / (scaled + SKEW));
}

/**
 * The host, in lower case, and any port that is not the scheme's own, of the `https:` or `http:`
 * URL `text`, as the parser reads it, where it names a host name and no user or password.
 */
export function hostOf(text: string): string | undefined {
    const trimmed = text.replace(/^[\x00-\x20]+|[\x00-\x20]+$/g, '').replace(/[\t\n\r]/g, '');
    const scheme = /^(https?):[/\\]*/i.exec(trimmed);
    if (scheme === null) {
        return undefined;
    }
    const rest = trimmed.slice(scheme[0].length);
    const end = rest.search(/[/?#\\]/);
    const authority = end < 0 ? rest : rest.slice(0, end);
    const at = authority.lastIndexOf('@');
    if (at >= 0 && !['', ':'].includes(authority.slice(0, at))) {
        return undefined;
    }
    const hosted = authority.slice(at + 1);
    const colon = hosted.lastIndexOf(':');
    const port = colon < 0 ? '' : hosted.slice(colon + 1);
    // Each escape is the byte it names, and a byte beyond ASCII is no host name here.
    const host = lower(
        (colon < 0 ? hosted : hosted.slice(0, colon)).replace(
            /%([0-9a-fA-F]{2})/g,
            (_, hex: string) => String.fromCharCode(parseInt(hex, 16)),
        ),
    );
    const labels = host.split('.');
    const last = labels.at(-1) === '' && labels.length > 1 ? labels.at(-2) : labels.at(-1);
    const sound =
        /^\d*$/.test(port) &&
        Number(port) <= 65_535 &&
        host !== '' &&
        labels.every((one) => one === '' || label(one)) &&
        !numeric(last ?? '');
    if (!sound) {
        return undefined;
    }
    const own = DEFAULT_PORTS[lower(scheme[1] ?? '')];
    const kept = port === '' || Number(port) === Number(own) ? '' : `:${Number(port)}`;
    return `${host}${kept}`;
}

/**
 * Whether `text` is a host name as DNS writes one: labels of 1 to 63 ASCII letters, digits and
 * hyphens, none beginning or ending with a hyphen, at most 253 bytes with one dot of the root
 * after them, and a last label that is no number.
 */
export function hostName(text: string): boolean {
    const name = text.endsWith('.') ? text.slice(0, -1) : text;
    const labels = name.split('.');
    return (
        name.length <= 253 &&
        labels.every((one) => /^[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?$/.test(one)) &&
        !numeric(labels.at(-1) ?? '')
    );
}

/** The parts of a URI, as RFC 3986's Appendix B splits one. */
export interface Parts {
    readonly scheme: string | undefined;
    readonly authority: string | undefined;
    readonly path: string;
    readonly query: string | undefined;
}

/** `text` split as RFC 3986's Appendix B splits a URI. */
export function split(text: string): Parts {
    const first = text.search(/[:/?#]/);
    const schemed = first > 0 && text[first] === ':';
    let rest = schemed ? text.slice(first + 1) : text;
    let authority: string | undefined;
    if (rest.startsWith('//')) {
        const after = rest.slice(2);
        const end = after.search(/[/?#]/);
        authority = end < 0 ? after : after.slice(0, end);
        rest = end < 0 ? '' : after.slice(end);
    }
    const hash = rest.indexOf('#');
    const before = hash < 0 ? rest : rest.slice(0, hash);
    const ask = before.indexOf('?');
    return {
        scheme: schemed ? text.slice(0, first) : undefined,
        authority,
        path: ask < 0 ? before : before.slice(0, ask),
        query: ask < 0 ? undefined : before.slice(ask + 1),
    };
}
