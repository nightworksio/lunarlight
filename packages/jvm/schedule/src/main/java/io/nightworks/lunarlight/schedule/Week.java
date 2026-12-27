package io.nightworks.lunarlight.schedule;

import java.util.List;

/** A window of chosen days, and its stretch for each instant it was asked about. */
public final class Week {
    private final String written;
    private final List<Stretch> stretches;

    Week(String written, List<Stretch> stretches) {
        this.written = written;
        this.stretches = stretches;
    }

    /** Its stretch for each instant, in their order. */
    public List<Stretch> stretches() {
        return stretches;
    }

    /** The window as every language writes it, which is what is kept of what a person wrote. */
    @Override
    public String toString() {
        return written;
    }
}
