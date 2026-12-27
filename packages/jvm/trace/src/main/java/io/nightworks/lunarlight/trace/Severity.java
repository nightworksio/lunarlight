package io.nightworks.lunarlight.trace;

/** How much a log record matters, from the least. */
public enum Severity {
    /** Every step. */
    TRACE,
    /** For whoever looks for a fault. */
    DEBUG,
    /** That something happened. */
    INFO,
    /** That something may go wrong. */
    WARN,
    /** That something went wrong. */
    ERROR,
    /** That the service cannot go on. */
    FATAL
}
