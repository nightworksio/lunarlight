package io.nightworks.lunarlight.secret;

/** A segment of a path: its name, and the parameters it may be given. */
final class Segment {
    /** A {@code #} that was percent-encoded, after which a key is a parameter by itself. */
    private static final String FRAGMENT = "%23";

    private static final String[] OPENERS = {"%3B", "%3F", FRAGMENT};

    private Segment() {}

    /**
     * Where the parameters of {@code segment} open, or its end where it has none: at its first
     * {@code ;}, or {@code ;}, {@code ?} or {@code #} that is percent-encoded, where a {@code =}
     * stands after it, or a key after such a {@code #}.
     */
    static int given(String segment) {
        int at = 0;
        while (at < segment.length() && opener(segment, at) == 0) {
            at++;
        }
        String held = segment.substring(at + opener(segment, at));
        boolean given =
                held.contains("=")
                        || held.contains("%3D")
                        || held.contains("%3d")
                        || segment.startsWith(FRAGMENT, at)
                                && Drawn.isKey(Escaped.read(held), false);
        return given ? at : segment.length();
    }

    /** How long what opens parameters at {@code at} is, or 0 where nothing does. */
    static int opener(String segment, int at) {
        if (segment.startsWith(";", at)) {
            return 1;
        }
        for (String opener : OPENERS) {
            if (segment.regionMatches(true, at, opener, 0, opener.length())) {
                return opener.length();
            }
        }
        return 0;
    }
}
