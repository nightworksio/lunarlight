package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.Given;

/** Which values a service makes afresh on every run, held to their shape. Each setter copies. */
public final class Fresh {
    /** No value: each is held to itself. */
    public static final Fresh NONE = new Fresh(false, false);

    /** What is fresh unless it is said: UUIDs, texts of 32 hexadecimal digits, and moments. */
    public static final Fresh STANDARD = new Fresh(true, true, 32);

    final boolean uuids;
    final boolean moments;
    final int[] hex;

    private Fresh(boolean uuids, boolean moments, int... hex) {
        this.uuids = uuids;
        this.moments = moments;
        this.hex = hex;
    }

    /** With UUIDs, or without them. */
    public Fresh uuids(boolean fresh) {
        return new Fresh(fresh, moments, hex);
    }

    /** With moments in RFC 3339, or without them. */
    public Fresh moments(boolean fresh) {
        return new Fresh(uuids, fresh, hex);
    }

    /** With texts of each number of hexadecimal digits in {@code digits}, and no others. */
    public Fresh hex(int... digits) {
        Given.here(digits, "digits");
        return new Fresh(uuids, moments, digits.clone());
    }
}
