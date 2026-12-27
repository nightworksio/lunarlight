package io.nightworks.lunarlight.trace;

/** What a service says of its work, each sent apart. */
public enum Signal {
    /** Spans. */
    TRACES,
    /** Points of metrics. */
    METRICS,
    /** Log records. */
    LOGS
}
