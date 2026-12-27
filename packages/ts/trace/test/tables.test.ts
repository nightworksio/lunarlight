// What is written in two languages is the same in both: the Rust crate's tables say what it is.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    DEFAULT_BOUNDS,
    ENCODINGS,
    FIELDS,
    GRPC_MESSAGE,
    GRPC_OK,
    GRPC_RETRYABLE,
    GRPC_STATUS,
    GRPC_UNKNOWN,
    KINDS,
    Limits,
    MOST_ANSWER,
    MOST_MEMBERS,
    OVERFLOW,
    PROMETHEUS,
    PROTO_VERSION,
    SCOPE,
    SECONDS_BOUNDS,
    SERVICE,
    SEVERITIES,
    SIGNALS,
    Status,
    TEMPORALITIES,
    TRACEPARENT,
    TRACESTATE,
    grpcPath,
    kindNumber,
    mediaType,
    recordsOf,
    severityNumber,
    severityText,
    temporalityNumber,
} from '../src/index.ts';
import { WEIGHTS } from '../src/queue.ts';

const crate = tables('trace');

test('the names, the bounds and the limits are the crate’s', () => {
    expect({
        DEFAULT_BOUNDS,
        MOST_ANSWER,
        MOST_MEMBERS,
        OVERFLOW,
        PROMETHEUS,
        PROTO_VERSION,
        SCOPE,
        SECONDS_BOUNDS,
        SERVICE,
        TRACEPARENT,
        TRACESTATE,
        LIMITS: new Limits().toJSON(),
        WEIGHTS,
    }).toEqual(
        Object.fromEntries(
            [
                'DEFAULT_BOUNDS',
                'MOST_ANSWER',
                'MOST_MEMBERS',
                'OVERFLOW',
                'PROMETHEUS',
                'PROTO_VERSION',
                'SCOPE',
                'SECONDS_BOUNDS',
                'SERVICE',
                'TRACEPARENT',
                'TRACESTATE',
                'LIMITS',
                'WEIGHTS',
            ].map((name) => [name, crate[name]]),
        ),
    );
});

test('every field of OTLP’s protobuf is numbered as the crate numbers it', () => {
    expect(FIELDS).toEqual(crate['FIELDS']);
});

test('every kind, severity, signal, encoding, status and temporality is the crate’s', () => {
    expect(Object.fromEntries(KINDS.map((kind) => [kind, kindNumber(kind)]))).toEqual(
        crate['KINDS'],
    );
    expect(
        Object.fromEntries(
            SEVERITIES.map((severity) => [
                severity,
                { number: severityNumber(severity), text: severityText(severity) },
            ]),
        ),
    ).toEqual(crate['SEVERITIES']);
    expect(
        Object.fromEntries(
            SIGNALS.map((signal) => [
                signal,
                { grpc_path: grpcPath(signal), records: recordsOf(signal) },
            ]),
        ),
    ).toEqual(crate['SIGNALS']);
    expect(
        Object.fromEntries(ENCODINGS.map((encoding) => [encoding, mediaType(encoding)])),
    ).toEqual(crate['ENCODINGS']);
    expect(
        Object.fromEntries(
            [Status.UNSET, Status.OK, Status.error('')].map((status) => [
                status.code,
                status.number(),
            ]),
        ),
    ).toEqual(crate['STATUSES']);
    expect(
        Object.fromEntries(
            TEMPORALITIES.map((temporality) => [temporality, temporalityNumber(temporality)]),
        ),
    ).toEqual(crate['TEMPORALITIES']);
    expect({
        message: GRPC_MESSAGE,
        ok: GRPC_OK,
        retryable: GRPC_RETRYABLE,
        status: GRPC_STATUS,
        unknown: GRPC_UNKNOWN,
    }).toEqual(crate['GRPC']);
});
