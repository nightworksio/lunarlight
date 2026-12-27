package io.nightworks.lunarlight.trace;

/** What the points of a metric count. */
public enum Temporality {
    /** What came since they were last read. */
    DELTA,
    /** Everything since the meter started. */
    CUMULATIVE
}
