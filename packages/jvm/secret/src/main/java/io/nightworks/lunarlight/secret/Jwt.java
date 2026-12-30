package io.nightworks.lunarlight.secret;

import org.jspecify.annotations.Nullable;

/** Where a JWT stands in a text: known by its shape, whatever is around it. */
final class Jwt {
    /** How every token's header, and a signed token's payload, opens. */
    private static final String OPENING = "eyJ";

    /** The fewest characters a token's header is written in. */
    private static final int SHORTEST_HEADER = 14;

    /** The most words, each closed by {@code _} or {@code -}, a token may be glued behind. */
    private static final int MOST_GLUED = 3;

    private static final int NONE = -1;

    final int start;
    final int end;

    private Jwt(int start, int end) {
        this.start = start;
        this.end = end;
    }

    /**
     * The first in {@code text} from {@code from} on, or none. Where a start that may begin one is
     * no token, no later start in its run is either, as each reads to where the run ends: the run
     * is passed over, and read once.
     */
    static @Nullable Jwt in(String text, int from) {
        int at = text.indexOf(OPENING, from);
        while (at >= 0) {
            if (!begins(text, at)) {
                at = text.indexOf(OPENING, at + OPENING.length());
                continue;
            }
            int end = token(text, at);
            if (end != NONE) {
                return new Jwt(at, end);
            }
            at = text.indexOf(OPENING, run(text, at));
        }
        return null;
    }

    private static boolean isBase64Url(char one) {
        return Characters.isAsciiAlphanumeric(one) || one == '-' || one == '_';
    }

    private static boolean isHex(char one) {
        return Characters.isAsciiDigit(one)
                || 'a' <= one && one <= 'f'
                || 'A' <= one && one <= 'F';
    }

    /** Where the characters base64url writes end, from {@code at} on. */
    private static int run(String text, int at) {
        int end = at;
        while (end < text.length() && isBase64Url(text.charAt(end))) {
            end++;
        }
        return end;
    }

    private static boolean isDot(String text, int at) {
        return at < text.length() && text.charAt(at) == '.';
    }

    /**
     * Whether a token may begin at {@code at}: at the start, after a character base64url does not
     * write, after an escape, {@code \n}, JSON's of a character by its code or a percent-encoded
     * byte, whose last characters are its own, or behind a name glued to it.
     */
    private static boolean begins(String text, int at) {
        if (at == 0 || !isBase64Url(text.charAt(at - 1))) {
            return true;
        }
        char before = text.charAt(at - 1);
        if (before == '_' || before == '-') {
            return glued(text, at);
        }
        boolean escaped =
                "nrt".indexOf(before) >= 0 && at >= 2 && text.charAt(at - 2) == '\\';
        boolean encoded =
                at >= 3
                        && text.charAt(at - 3) == '%'
                        && isHex(text.charAt(at - 2))
                        && isHex(before);
        boolean jsonEscaped =
                at >= 6
                        && text.startsWith("\\u", at - 6)
                        && isHex(text.charAt(at - 4))
                        && isHex(text.charAt(at - 3))
                        && isHex(text.charAt(at - 2))
                        && isHex(before);
        return escaped || encoded || jsonEscaped;
    }

    /**
     * Whether what is glued in front of a token at {@code at}, back to where its run of base64url
     * begins, is no more than {@link #MOST_GLUED} words, each closed by {@code _} or {@code -}. It
     * looks no further back than the word past them.
     */
    private static boolean glued(String text, int at) {
        int joints = 0;
        for (int back = at - 1; back >= 0 && isBase64Url(text.charAt(back)); back--) {
            char one = text.charAt(back);
            if ((one == '_' || one == '-') && ++joints > MOST_GLUED) {
                return false;
            }
        }
        return true;
    }

    /** Where the token that starts at {@code start} ends, or {@link #NONE} where none does. */
    private static int token(String text, int start) {
        int header = run(text, start);
        if (header - start < SHORTEST_HEADER || !isDot(text, header)) {
            return NONE;
        }
        int end = encrypted(text, header + 1);
        return end == NONE ? signed(text, header + 1) : end;
    }

    /** The end of an encrypted key, empty or not, and three parts that are not empty. */
    private static int encrypted(String text, int from) {
        int at = run(text, from);
        for (int part = 0; part < 3; part++) {
            if (!isDot(text, at)) {
                return NONE;
            }
            int end = run(text, at + 1);
            if (end == at + 1) {
                return NONE;
            }
            at = end;
        }
        return at;
    }

    /** The end of a payload that opens as a header does, and a signature, empty or not. */
    private static int signed(String text, int from) {
        if (!text.startsWith(OPENING, from)) {
            return NONE;
        }
        int at = run(text, from);
        return isDot(text, at) ? run(text, at + 1) : NONE;
    }
}
