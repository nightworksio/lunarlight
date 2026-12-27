package io.nightworks.lunarlight.problem;

/** Where a problem stands with respect to being put right. */
public enum State {
    /** The reader can put it right where they read of it. */
    ACTIONABLE,
    /** The reader has to act on it somewhere else. */
    GUIDED,
    /** What raised it can put it right, once told to. */
    REMEDIABLE,
    /** Nobody knows how to put it right. */
    UNKNOWN,
    /** The reader said that they know of it. */
    SUPPRESSED
}
