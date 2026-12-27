package io.nightworks.lunarlight.trace;

/** What a span is to the work around it. */
public enum SpanKind {
    /** Work inside the service. */
    INTERNAL,
    /** A request the service answers. */
    SERVER,
    /** A request the service sends. */
    CLIENT,
    /** A message the service hands to a queue. */
    PRODUCER,
    /** A message the service takes from one. */
    CONSUMER
}
