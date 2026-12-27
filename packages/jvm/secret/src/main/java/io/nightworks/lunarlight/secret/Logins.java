package io.nightworks.lunarlight.secret;

import java.util.function.IntPredicate;

/**
 * The logins in a text of many addresses, read once. What follows an address's {@code ://} is
 * looked through for the end of its host, a {@code :}, an {@code @} and white space, each of which
 * may stand far behind it. A text is a stranger's, so where each stands is kept from one address to
 * the next, and no character is looked at once for every address in front of it.
 *
 * <p>Each is asked for by where a {@code ://} ends, for places that only grow. Where a segment ends
 * is asked ahead of them, so an address in front of it may lose more than its login, and never
 * less.
 */
final class Logins {
    static final int NONE = -1;

    private static final String AFTER_SCHEME = "://";

    private final String text;
    private final Ahead paths;
    private final Ahead colons;
    private final Ahead noDigits;
    private final Ahead closes;
    private final Ahead addresses;
    private final Ahead whites;
    private final Ahead hostEnds;
    private final LastAt authority = new LastAt();
    private final LastAt host = new LastAt();

    Logins(String text) {
        this.text = text;
        paths = new Ahead(at -> opensPath(text.charAt(at)));
        colons = new Ahead(at -> text.charAt(at) == ':');
        noDigits = new Ahead(at -> !Characters.isAsciiDigit(text.charAt(at)));
        closes = new Ahead(at -> text.charAt(at) == '@');
        addresses = new Ahead(at -> text.startsWith(AFTER_SCHEME, at));
        whites = new Ahead(at -> Characters.isWhite(text.charAt(at)));
        hostEnds =
                new Ahead(
                        at ->
                                opensPath(text.charAt(at))
                                        || Characters.isWhite(text.charAt(at)));
    }

    /** Whether a character opens an address's path, query or fragment. */
    static boolean opensPath(int character) {
        return character == '/' || character == '?' || character == '#';
    }

    /** Where the path, the query or the fragment opens, from {@code start} on. */
    int path(int start) {
        return paths.first(start);
    }

    /**
     * Where the login ends in what follows an address's {@code ://}, from {@code start} on: at the
     * {@code @} that closes it, or {@link #NONE}.
     *
     * <p>An authority of {@code <name>:<password>} without an {@code @}, followed by one in the
     * same word, is a password cut short by a {@code /}, {@code ?} or {@code #} it should have
     * encoded, and the login runs to the last {@code @} in front of the host. One without a colon
     * is a host, one whose colon is followed by digits alone a host and its port, and one that
     * opens on {@code [} an IPv6 address.
     */
    int ends(int start) {
        int ends = path(start);
        int closed = authority.within(start, ends);
        if (closed != NONE) {
            return closed;
        }
        int colon = colons.first(start);
        if (colon >= ends
                || text.startsWith("[", start)
                || noDigits.first(colon + 1) >= ends) {
            return NONE;
        }
        // It has to stand in the same word and in front of any other address.
        int at = closes.first(ends);
        if (at == text.length() || whites.first(ends) < at || addresses.first(ends) < at) {
            return NONE;
        }
        int more = host.within(at + 1, hostEnds.first(at + 1));
        return more == NONE ? at : more;
    }

    /** Where the next of what is looked for is, asked for places that only grow. */
    private final class Ahead {
        private final IntPredicate isAt;
        private int found = NONE;

        Ahead(IntPredicate isAt) {
            this.isAt = isAt;
        }

        /** Where the first from {@code start} on is, or the length of the text. */
        int first(int start) {
            if (found < start) {
                found = start;
                while (found < text.length() && !isAt.test(found)) {
                    found++;
                }
            }
            return found;
        }
    }

    /** Where the last {@code @} in front of an end is, looked for once for each end. */
    private final class LastAt {
        private int ends = NONE;
        private int found = NONE;

        /** The last from {@code start} to {@code end}, or {@link #NONE}. */
        int within(int start, int end) {
            if (ends != end) {
                ends = end;
                found = end - 1;
                while (found >= start && text.charAt(found) != '@') {
                    found--;
                }
            }
            return found < start ? NONE : found;
        }
    }
}
