package io.nightworks.lunarlight.doctor;

/** How a check came out. */
public enum Status {
    /** It holds. */
    OK,
    /** It holds, and something is worth a look. */
    WARN,
    /** It does not hold. */
    FAIL,
    /** It was not asked. */
    SKIP
}
