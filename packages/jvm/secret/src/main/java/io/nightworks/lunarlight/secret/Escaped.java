package io.nightworks.lunarlight.secret;

/**
 * What a percent-encoded text stands for. A rule of an address asks for ASCII alone, a {@code /}, a
 * {@code :} or the letters of a key, and each may be written as an escape. So a rule reads what the
 * text stands for, and what it withholds is found again in the text as it is written.
 */
final class Escaped {
    private static final int LENGTH = "%3A".length();

    private Escaped() {}

    /** Whether an escape of an ASCII character opens at {@code at}: any other stays as it is. */
    private static boolean opens(String text, int at) {
        return at + LENGTH <= text.length()
                && text.charAt(at) == '%'
                && text.charAt(at + 1) >= '0'
                && text.charAt(at + 1) <= '7'
                && isHex(text.charAt(at + 2));
    }

    /** {@code text} with each escape as its character, once, so {@code %253A} is {@code %3A}. */
    static String read(String text) {
        if (text.indexOf('%') < 0) {
            return text;
        }
        StringBuilder read = new StringBuilder();
        int at = 0;
        while (at < text.length()) {
            boolean escaped = opens(text, at);
            read.append(
                    escaped
                            ? (char) Integer.parseInt(text.substring(at + 1, at + LENGTH), 16)
                            : text.charAt(at));
            at += escaped ? LENGTH : 1;
        }
        return read.toString();
    }

    /**
     * {@code text}, which was read, with a space for each byte past ASCII that is written as an
     * escape: it is a part of a letter, and its digits are none of the text's.
     */
    static String parted(String text) {
        StringBuilder parted = new StringBuilder();
        int at = 0;
        while (at < text.length()) {
            boolean foreign =
                    at + LENGTH <= text.length()
                            && text.charAt(at) == '%'
                            && isHex(text.charAt(at + 1))
                            && isHex(text.charAt(at + 2))
                            && text.charAt(at + 1) > '7';
            parted.append(foreign ? ' ' : text.charAt(at));
            at += foreign ? LENGTH : 1;
        }
        return parted.toString();
    }

    private static boolean isHex(char one) {
        return one < 0x80 && Character.digit(one, 16) >= 0;
    }

    /**
     * Where in {@code text} the character is that is {@code readAt} past the one at {@code from},
     * in what the text stands for.
     */
    static int writtenAt(String text, int readAt, int from) {
        int at = from;
        for (int read = 0; read < readAt; read++) {
            at += opens(text, at) ? LENGTH : 1;
        }
        return at;
    }
}
