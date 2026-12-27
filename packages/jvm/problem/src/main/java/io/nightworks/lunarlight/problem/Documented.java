package io.nightworks.lunarlight.problem;

/** A problem as its document. */
public final class Documented {
    private final String document;
    private final int exit;

    Documented(String document, int exit) {
        this.document = document;
        this.exit = exit;
    }

    /** The document of RFC 9457, as every language writes it, to be sent as it is. */
    public String document() {
        return document;
    }

    /** What a process that ends on it exits with. */
    public int exit() {
        return exit;
    }
}
