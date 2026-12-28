package io.nightworks.lunarlight.secret;

/**
 * The value of a {@code Refresh} with the URL after its time shown as a URL is, by the steps the
 * HTML standard reads one in: a time, a {@code ;}, a {@code ,} or white space, and the URL, after
 * {@code url=} or not and in quotes or not.
 */
final class Refresh {
    private static final String NAME = "url";

    private Refresh() {}

    /**
     * What follows the closing quote is read by nobody and withheld. A value that is no {@code
     * Refresh} is shown as a URL whole.
     */
    static String shown(String value) {
        int opens = url(value);
        String front = value.substring(0, opens);
        String url = value.substring(opens);
        if (opens == 0 || !url.startsWith("\"") && !url.startsWith("'")) {
            return front + HeaderValues.address(url);
        }
        int closes = url.indexOf(url.charAt(0), 1);
        if (closes < 0) {
            return front + url.charAt(0) + HeaderValues.address(url.substring(1));
        }
        String after = url.substring(closes + 1);
        return front
                + url.charAt(0)
                + HeaderValues.address(url.substring(1, closes))
                + url.charAt(0)
                + (Characters.trimmed(after).isEmpty() ? after : Secret.REDACTED);
    }

    /** Where in {@code value} the URL opens, or its start where it opens with no time. */
    private static int url(String value) {
        int time = pastWhite(value, 0);
        int ends = time;
        while (ends < value.length()
                && (Characters.isAsciiDigit(value.charAt(ends)) || value.charAt(ends) == '.')) {
            ends++;
        }
        int parted = pastWhite(value, ends);
        if (parted < value.length() && ";,".indexOf(value.charAt(parted)) >= 0) {
            parted++;
        }
        if (ends == time || parted == ends) {
            return 0;
        }
        int opens = pastWhite(value, parted);
        if (!value.regionMatches(true, opens, NAME, 0, NAME.length())) {
            return opens;
        }
        int equals = pastWhite(value, opens + NAME.length());
        return value.startsWith("=", equals) ? pastWhite(value, equals + 1) : opens;
    }

    /** Where what is no white space in ASCII, as the HTML standard has it, is from {@code from}. */
    private static int pastWhite(String text, int from) {
        int at = from;
        while (at < text.length() && "\t\n\f\r ".indexOf(text.charAt(at)) >= 0) {
            at++;
        }
        return at;
    }
}
