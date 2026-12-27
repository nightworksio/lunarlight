package io.nightworks.lunarlight.trace;

/** How what is sent to a collector is written. */
public enum Encoding {
    /** OTLP in JSON. */
    JSON,
    /** OTLP in binary protobuf. */
    PROTOBUF,
    /** OTLP over gRPC. */
    GRPC
}
