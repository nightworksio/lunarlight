package io.nightworks.lunarlight.problem;

/** How bad a problem is. */
public enum Severity {
    /** Something worth knowing. */
    ADVISORY,
    /** Something that went on, and may not the next time. */
    WARNING,
    /** Something that did not happen. */
    ERROR,
    /** Something that takes more down with it. */
    CRITICAL
}
