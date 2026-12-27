package io.nightworks.lunarlight.secret;

import java.util.function.IntPredicate;

/**
 * What Unicode says of a character, as every language of the kit reads it: by tables of one
 * version, since a platform's own are of whichever version it was built with.
 */
final class Characters {
    private static final Characters ALPHABETIC = new Characters(UnicodeTables.ALPHABETIC);
    private static final Characters LOWERCASE = new Characters(UnicodeTables.LOWERCASE);
    private static final Characters NUMERIC = new Characters(UnicodeTables.NUMERIC);
    private static final Characters WHITE_SPACE = new Characters(UnicodeTables.WHITE_SPACE);

    private final int[] first;
    private final int[] last;

    private Characters(String table) {
        String[] ranges = table.trim().split(" ");
        first = new int[ranges.length];
        last = new int[ranges.length];
        for (int place = 0; place < ranges.length; place++) {
            int dash = ranges[place].indexOf('-');
            first[place] = Integer.parseInt(ranges[place].substring(0, dash), 16);
            last[place] = Integer.parseInt(ranges[place].substring(dash + 1), 16);
        }
    }

    private boolean holds(int character) {
        int low = 0;
        int high = first.length - 1;
        while (low <= high) {
            int middle = (low + high) >>> 1;
            if (character < first[middle]) {
                high = middle - 1;
            } else if (character > last[middle]) {
                low = middle + 1;
            } else {
                return true;
            }
        }
        return false;
    }

    static boolean isWhite(int character) {
        return WHITE_SPACE.holds(character);
    }

    static boolean isAlphabetic(int character) {
        return ALPHABETIC.holds(character);
    }

    static boolean isLowercase(int character) {
        return LOWERCASE.holds(character);
    }

    static boolean isNumeric(int character) {
        return NUMERIC.holds(character);
    }

    static boolean isAsciiDigit(int character) {
        return '0' <= character && character <= '9';
    }

    static boolean isAsciiAlphanumeric(int character) {
        return 'A' <= character && character <= 'Z'
                || 'a' <= character && character <= 'z'
                || isAsciiDigit(character);
    }

    /** Where in {@code text} the first character {@code wanted} takes is, or its length. */
    static int indexOr(String text, IntPredicate wanted) {
        int at = 0;
        while (at < text.length()) {
            int character = text.codePointAt(at);
            if (wanted.test(character)) {
                return at;
            }
            at += Character.charCount(character);
        }
        return at;
    }

    /** {@code text} without the white space at either end. */
    static String trimmed(String text) {
        int start = indexOr(text, character -> !isWhite(character));
        int end = text.length();
        while (end > start && isWhite(text.codePointBefore(end))) {
            end -= Character.charCount(text.codePointBefore(end));
        }
        return text.substring(start, end);
    }
}
