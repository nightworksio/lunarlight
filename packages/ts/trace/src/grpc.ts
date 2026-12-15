// OTLP over gRPC as far as it is bytes: the path each signal's service is called at, a message framed
// as gRPC frames one, and the status a collector answers with, read. What sends it over HTTP/2 is a
// runtime's: an export over gRPC is a request as any other here, sent by a client that speaks
// HTTP/2 and hands the answer's trailers back among its headers.

import { trimmedWhite } from '@nightworksio/lunarlight-bytes';

import type { Signal } from './signal.ts';

/** The media type of a gRPC call whose messages are protobuf. */
export const GRPC = 'application/grpc';

/** The header, or the trailer, a gRPC answer says its status in. */
export const GRPC_STATUS = 'grpc-status';

/** The header, or the trailer, a gRPC answer says why in, where its status is not `0`. */
export const GRPC_MESSAGE = 'grpc-message';

/** The status of a call that went well. */
export const GRPC_OK = 0;

/** The status of a call whose answer said none, as gRPC reads one: an error of an unknown kind. */
export const GRPC_UNKNOWN = 2;

/**
 * The statuses OTLP says a client may send again after: the call was cancelled, ran out of time,
 * found the collector out of room, was aborted, out of range, the collector away, or its data lost.
 */
export const GRPC_RETRYABLE: readonly number[] = Object.freeze([1, 4, 8, 10, 11, 14, 15]);

/** The most bytes of one message read from a gRPC answer: a partial success, which is a few hundred. */
const MOST_MESSAGE = 64 << 10;

/** The path the collector's service for `signal` is called at: its service's full name and its one method. */
export function grpcPath(signal: Signal): string {
    const service = {
        traces: 'trace.v1.Trace',
        metrics: 'metrics.v1.Metrics',
        logs: 'logs.v1.Logs',
    };
    return `/opentelemetry.proto.collector.${service[signal]}Service/Export`;
}

/**
 * `message` framed as gRPC frames one: a byte that says it is not compressed, its length in four
 * bytes, big-endian, and the message.
 */
export function framed(message: Uint8Array): Uint8Array<ArrayBuffer> {
    const out = new Uint8Array(message.length + 5);
    new DataView(out.buffer).setUint32(1, message.length);
    out.set(message, 5);
    return out;
}

/**
 * The first message `body` frames; none where it frames none whole, or one that is compressed, which
 * no request here asked for, or one longer than a collector's answer is.
 */
export function unframed(body: Uint8Array): Uint8Array | undefined {
    if (body.length < 5 || body[0] !== 0) {
        return undefined;
    }
    const length = new DataView(body.buffer, body.byteOffset, body.byteLength).getUint32(1);
    if (length > MOST_MESSAGE || body.length < 5 + length) {
        return undefined;
    }
    return body.subarray(5, 5 + length);
}

/**
 * The status a gRPC answer's headers and trailers say, `status` being the value of its
 * `grpc-status`: {@link GRPC_UNKNOWN} where it says none, or one that is no number, as gRPC reads
 * such an answer.
 */
export function grpcStatus(status: string | undefined): number {
    const digits = status === undefined ? undefined : trimmedWhite(status);
    if (digits === undefined || !/^\+?[0-9]+$/u.test(digits)) {
        return GRPC_UNKNOWN;
    }
    const read = Number(digits);
    return read <= 0xffff_ffff ? read : GRPC_UNKNOWN;
}
