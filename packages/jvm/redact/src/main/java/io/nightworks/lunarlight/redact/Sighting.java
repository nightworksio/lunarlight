package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.Answer;

/**
 * A secret found in a text: what found it and where it starts, and neither a part of it nor how
 * long it is, so it may be printed.
 */
public final class Sighting {
    private final String rule;
    private final int offset;
    private final int line;

    Sighting(Answer read) {
        rule = read.text("rule");
        offset = read.count("offset");
        line = read.count("line");
    }

    /** The rule that found it, as a report names it. */
    public String rule() {
        return rule;
    }

    /** The byte of the text in UTF-8 it starts at. */
    public int offset() {
        return offset;
    }

    /** The line that is on, from 1. */
    public int line() {
        return line;
    }

    @Override
    public String toString() {
        return rule + " on line " + line;
    }
}
