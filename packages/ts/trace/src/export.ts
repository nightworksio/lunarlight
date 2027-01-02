// Where spans, metrics and log records are sent, the request that sends them, and what came of it.

import { jsonMembers, jsonUnique, lower, utf8 } from '@nightworksio/lunarlight-shared';
import {
    type HttpRequest,
    type HttpResponse,
    HttpError,
    type Unanswered,
    header,
    httpRequest,
    misdirected,
    succeeded,
} from '@nightworksio/lunarlight-http';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';
import {
    type Misdirected,
    type Secret,
    SecretText,
    type SecretTextLike,
    inspectedAs,
} from '@nightworksio/lunarlight-secret';

import {
    GRPC,
    GRPC_OK,
    GRPC_RETRYABLE,
    GRPC_STATUS,
    framed,
    grpcPath,
    grpcStatus,
    unframed,
} from './grpc.ts';
import * as messages from './messages.ts';
import { protoRejected } from './proto.ts';
import {
    type Encoding,
    PROTOBUF,
    type Signal,
    mediaType,
    recordsOf,
    rejectedOf,
} from './signal.ts';

/** The most bytes of a collector's answer that are read: its partial success, or the words of its refusal. */
export const MOST_ANSWER: number = 64 << 10;

/**
 * A collector's address for one signal, how what is sent to it is written, and the headers each
 * request to it carries, such as the key it is let in by.
 *
 * A collector's address often carries a token, in its query or before its host, and its headers
 * the key it lets a service in by, so the whole address is held as a secret, however it was handed
 * over, and so is each header's value. It shows its encoding and its host alone, wherever it is
 * shown: as text, as JSON and in Node's inspector.
 */
export class Endpoint {
    /** How what is sent to it is written. */
    readonly encoding: Encoding;
    /** The host its address names, without its port: the one part of it that is shown. */
    readonly host: string;
    readonly #url: SecretText;
    readonly #headers: readonly (readonly [string, SecretText])[];

    private constructor(
        url: SecretText,
        encoding: Encoding,
        headers: readonly (readonly [string, SecretText])[],
    ) {
        this.encoding = encoding;
        this.host = hostOf(url.expose());
        this.#url = SecretText.of(url.whole());
        this.#headers = headers;
    }

    /**
     * The collector at `url`, the whole address what is held is posted to as OTLP in JSON, as
     * `https://collector.example/v1/traces`. The whole of it is held as a secret.
     */
    static json(url: SecretTextLike): Endpoint {
        return new Endpoint(SecretText.of(url), 'json', []);
    }

    /**
     * The collector at `url`, the whole address what is held is posted to as OTLP in binary
     * protobuf: the encoding every collector takes, and the smaller. The whole of it is held as a
     * secret.
     */
    static protobuf(url: SecretTextLike): Endpoint {
        return new Endpoint(SecretText.of(url), 'protobuf', []);
    }

    /**
     * The collector at `origin`, as `https://collector.example:4317`, called over gRPC at the path
     * of the service that takes `signal`: a request that only a client of HTTP/2 that hands back an
     * answer's trailers sends. The whole address is held as a secret.
     */
    static grpc(origin: SecretTextLike, signal: Signal): Endpoint {
        return new Endpoint(SecretText.of(origin).and(grpcPath(signal)), 'grpc', []);
    }

    /**
     * The same, each request carrying the header `name` of `value` beside the others, which a
     * request shows redacted wherever it is shown, as a collector's header is the key it lets a
     * service in by.
     */
    header(name: string, value: Secret): Endpoint {
        return new Endpoint(this.#url, this.encoding, [
            ...this.#headers,
            [name, SecretText.of(value)],
        ]);
    }

    /**
     * The bound secret an export would take where it may not go, of the address or of a header, and
     * the host, or nothing where each may go to the collector. A client asks it of every request it
     * sends. This asks it of the endpoint, for whoever hands an export to a client that does not.
     * The address, held whole as a secret, has the name of the one bound secret in it.
     */
    misdirected(): Misdirected | undefined {
        return misdirected(this.#request(new Uint8Array()));
    }

    /** The export of `records` records of `signal`, `body` the request that sends them. */
    exported(signal: Signal, records: number, body: Uint8Array<ArrayBuffer>): Export {
        return new Export(signal, records, this.host, this.#request(body));
    }

    /** Its encoding and its host. */
    toJSON(): object {
        return { encoding: this.encoding, host: this.host };
    }

    /** Its encoding and its host. */
    toString(): string {
        return `Endpoint(${this.encoding}, ${this.host})`;
    }

    /** The request that posts `body`, written in its encoding: framed, and saying that it reads the answer's trailers, over gRPC. */
    #request(body: Uint8Array<ArrayBuffer>): HttpRequest {
        const grpc = this.encoding === 'grpc';
        const headers: (readonly [string, SecretText])[] = [
            ['content-type', SecretText.of(mediaType(this.encoding))],
        ];
        if (grpc) {
            headers.push(['te', SecretText.of('trailers')]);
        }
        return httpRequest({
            method: 'POST',
            url: this.#url,
            headers: [...headers, ...this.#headers],
            body: grpc ? framed(body) : body,
            mostBytes: MOST_ANSWER,
        });
    }
}

inspectedAs(Endpoint, 'Endpoint', (endpoint) => endpoint.toJSON());

/**
 * The host `url` names: what stands after its scheme and before its path, its query or its fragment,
 * without what comes before an `@`, which is a user and may be a password, or its port. Empty where
 * it names none.
 */
function hostOf(url: string): string {
    const scheme = url.indexOf('://');
    const rest = scheme < 0 ? url : url.slice(scheme + 3);
    const ends = rest.search(/[/?#]/u);
    const authority = ends < 0 ? rest : rest.slice(0, ends);
    const host = authority.slice(authority.lastIndexOf('@') + 1);
    if (host.startsWith('[')) {
        // An address of IPv6 up to its `]`, and the whole of one that has none.
        return host.slice(0, host.indexOf(']') + 1) || host;
    }
    const port = host.indexOf(':');
    return port < 0 ? host : host.slice(0, port);
}

/** What came of a tracer's spans, a logger's records or a meter's points so far. */
export interface Counts {
    /** Records that ended and were kept to be sent. */
    readonly ended: number;
    /** Records that ended while as many were held as the limits allow, and were not kept. */
    readonly dropped: number;
    /** Spans that were not begun, as the host gave no random bytes to draw their ids from. */
    readonly undrawn: number;
    /** Records the collector took. */
    readonly sent: number;
    /** Records the collector answered that it did not take, of a request it took in part. */
    readonly rejected: number;
    /** Records of a request the collector did not answer, or refused whole, or whose send was cut before it answered. */
    readonly failed: number;
}

/** What is counted, as a count changes it. */
export type Counting = { -readonly [K in keyof Counts]: Counts[K] };

/** No record counted. */
export function noCounts(): Counting {
    return { ended: 0, dropped: 0, undrawn: 0, sent: 0, rejected: 0, failed: 0 };
}

/** Counts what `settled` says came of `records` records sent: how many were taken, or an error. */
export function settleCounts(
    counts: Counting,
    records: number,
    settled: number | ExportError,
): void {
    if (settled instanceof ExportError) {
        counts.failed += records;
    } else {
        counts.sent += settled;
        counts.rejected += records - settled;
    }
}

/**
 * Records taken from a tracer, a logger or a meter and written as the request that sends them. It
 * shows what and how many it sends, and the host it sends them to: its request's address and headers
 * may each carry a credential.
 */
export class Export {
    /** What it sends. */
    readonly signal: Signal;
    /** How many records it sends: spans, data points or log records. */
    readonly records: number;
    /** The host it sends them to. */
    readonly host: string;
    /** The request that sends them. */
    readonly request: HttpRequest;

    constructor(signal: Signal, records: number, host: string, request: HttpRequest) {
        this.signal = signal;
        this.records = records;
        this.host = host;
        this.request = request;
    }

    /** What and how many it sends, and the host it sends them to. */
    toJSON(): object {
        return { signal: this.signal, records: this.records, host: this.host };
    }

    /** What and how many it sends, and the host it sends them to. */
    toString(): string {
        return `Export(${this.records} ${recordsOf(this.signal)} to ${this.host})`;
    }
}

inspectedAs(Export, 'Export', (sent) => sent.toJSON());

/** What was lost of each signal, as an error says it. */
const LOST: Readonly<Record<Signal, (records: number) => Message>> = {
    traces: messages.lostTraces,
    metrics: messages.lostMetrics,
    logs: messages.lostLogs,
};

/** Why records sent to a collector were not taken, by the name it has in every language. */
export type ExportKind = 'unanswered' | 'refused' | 'failed';

/**
 * Why records sent to a collector were not taken. They are counted as failed, and not sent again: a
 * trace is worth less than the memory that would hold it until the collector is back. Its message
 * says what happened and how many records were lost, never the collector's address.
 */
export class ExportError extends Error implements Says {
    override readonly name = 'ExportError';
    /** What it says, in no language. */
    readonly said: Said;
    /** Its kind: the collector did not answer, refused with a status, or failed over gRPC. */
    readonly kind: ExportKind;
    /** What was sent. */
    readonly signal: Signal;
    /** How many records the request sent, which were lost. */
    readonly records: number;
    /** How the request went unanswered, of an error of kind `unanswered`. */
    readonly unanswered: Unanswered | undefined;
    /** The HTTP status of an error of kind `refused`, or the gRPC status of one of kind `failed`. */
    readonly status: number | undefined;

    private constructor(
        kind: ExportKind,
        signal: Signal,
        records: number,
        unanswered: Unanswered | undefined,
        status: number | undefined,
    ) {
        const lost = LOST[signal](records);
        const message = {
            unanswered: () => messages.exportUnanswered(String(unanswered), lost),
            refused: () => messages.exportRefused(Number(status), lost),
            failed: () => messages.exportFailed(Number(status), lost),
        }[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.signal = signal;
        this.records = records;
        this.unanswered = unanswered;
        this.status = status;
    }

    /** The collector did not answer `records` records of `signal`, as `unanswered` says. */
    static unansweredBy(signal: Signal, unanswered: Unanswered, records: number): ExportError {
        return new ExportError('unanswered', signal, records, unanswered, undefined);
    }

    /** The collector answered `records` records of `signal` with the HTTP status `status`. */
    static refused(signal: Signal, status: number, records: number): ExportError {
        return new ExportError('refused', signal, records, undefined, status);
    }

    /** The collector answered `records` records of `signal` over gRPC with the status `status`. */
    static failed(signal: Signal, status: number, records: number): ExportError {
        return new ExportError('failed', signal, records, undefined, status);
    }

    /**
     * Whether the next request may fare better, as OTLP says of a collector that is busy or
     * unreached: one that was never made, timed out or broke off, was refused with `429`, `502`,
     * `503` or `504`, or failed with a gRPC status OTLP says may be retried. A caller waits before it
     * flushes again where it may.
     */
    mayPass(): boolean {
        switch (this.kind) {
            case 'unanswered':
                return ['unconnected', 'broken', 'timed_out'].includes(String(this.unanswered));
            case 'refused':
                return [429, 502, 503, 504].includes(Number(this.status));
            case 'failed':
                return GRPC_RETRYABLE.includes(Number(this.status));
        }
    }
}

/**
 * What `answer` says came of `records` records of `signal` sent: how many the collector took, which is
 * all of them but those its partial success says it did not.
 *
 * An answer is read as it says it is written: a gRPC answer, which says its status in
 * `grpc-status`, by that status and the message it frames; one in protobuf as protobuf; any other as
 * JSON. A collector answers in the encoding it was sent, so the endpoint need not be asked.
 *
 * @throws {@link ExportError} where the collector did not answer, or answered with a status other
 *     than a success
 */
export function settled(signal: Signal, records: number, answer: HttpResponse | HttpError): number {
    if (answer instanceof HttpError) {
        throw ExportError.unansweredBy(signal, answer.kind, records);
    }
    if (!succeeded(answer)) {
        throw ExportError.refused(signal, answer.status, records);
    }
    const body =
        typeof answer.body === 'string' ? utf8(answer.body) : (answer.body ?? new Uint8Array());
    const given = header(answer.headers, 'content-type');
    const media = given === undefined ? undefined : lower(given);
    const said = header(answer.headers, GRPC_STATUS);
    let rejected: bigint;
    if (said !== undefined || media?.startsWith(GRPC) === true) {
        const status = grpcStatus(said);
        if (status !== GRPC_OK) {
            // Its `grpc-message` is the collector's words, which are not kept: they may say back
            // what was sent.
            throw ExportError.failed(signal, status, records);
        }
        const message = unframed(body);
        rejected = message === undefined ? 0n : protoRejected(message);
    } else if (media?.startsWith(PROTOBUF) === true) {
        rejected = protoRejected(body);
    } else {
        rejected = jsonRejected(signal, body);
    }
    // A count past what a number holds is past every count of records, and is still read as one.
    return Math.max(records - Number(rejected), 0);
}

/**
 * How many records a collector's answer in JSON says it did not take: its `partialSuccess`'s count
 * of those rejected, a number written as an integer or one in a string, as proto3's JSON writes it;
 * none where it says nothing that can be read, or a count past what 64 bits hold. The answer is read
 * as the Rust crate reads it, so that a count written `5.0` or `1e2` says none in every language,
 * and so does an answer that names a member twice, as another reader may keep the other of the two.
 */
function jsonRejected(signal: Signal, body: Uint8Array): bigint {
    const partial = jsonMembers(jsonUnique(body, true)?.['partialSuccess']);
    const rejected = partial?.[rejectedOf(signal)];
    let count = 0n;
    if (typeof rejected === 'bigint') {
        count = rejected;
    } else if (typeof rejected === 'string' && /^\+?\d+$/u.test(rejected)) {
        count = BigInt(rejected);
    }
    return BigInt.asUintN(64, count) === count ? count : 0n;
}
