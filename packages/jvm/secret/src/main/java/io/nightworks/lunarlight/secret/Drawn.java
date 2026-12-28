package io.nightworks.lunarlight.secret;

import java.util.StringJoiner;

/**
 * What tells a key from a name where it stands in a path, by its letters alone. A key is drawn at
 * random, and a name is written by somebody: a title, a date and a version are made of words and
 * numbers. So a text is read piece by piece, and a word or a number says nothing of a key.
 */
final class Drawn {
    /**
     * The most characters of a piece that says nothing of what it stands in: {@code Q4} and {@code
     * 3D} are in titles, and a key is cut as short. The words of a name are as long on the average
     * at the least.
     */
    static final int SHORT = 3;

    /** The most digits of a number that ends words written together, {@code getUserById2}. */
    static final int MOST_NUMBER = 4;

    /** The length of a commit's hash. */
    static final int COMMIT = 40;

    /** What parts the pieces of a name or of a key. */
    static final String JOINTS = "_:.=+-";

    private Drawn() {}

    /**
     * Whether {@code text} reads as a key rather than as a name: a word of it opens as a vendor's
     * keys do, or a run of ASCII letters and digits and {@link #JOINTS} in it is drawn at random,
     * or all its runs together are. Another character, percent-encoded or not, ends a run, and
     * hides none.
     *
     * @param afterACommitWord whether forty hexadecimal digits in it are a commit's hash
     */
    static boolean isKey(String text, boolean afterACommitWord) {
        String parted = Escaped.parted(text);
        for (Prefix prefix : Prefix.ALL) {
            if (prefix.opensAKeyIn(parted)) {
                return true;
            }
        }
        StringJoiner together = new StringJoiner("_");
        int start = 0;
        for (int at = 0; at <= parted.length(); at++) {
            if (at < parted.length() && isRead(parted.charAt(at))) {
                continue;
            }
            String run = parted.substring(start, at);
            start = at + 1;
            if (!run.isEmpty()) {
                together.add(run);
            }
            if (isDrawn(run, afterACommitWord)) {
                return true;
            }
        }
        return isDrawn(together.toString(), afterACommitWord);
    }

    private static boolean isRead(char one) {
        return Characters.isAsciiAlphanumeric(one) || joins(one);
    }

    /**
     * Whether {@code text}, a run, is long, and holds a piece that is long on its own and no word,
     * or a capital, a small letter and a digit in what is no word. A digest after the name of its
     * hash, {@code sha256:…}, is a name.
     */
    private static boolean isDrawn(String text, boolean afterACommitWord) {
        if (text.length() < Withholder.KEY_LENGTH) {
            return false;
        }
        Pieces pieces = new Pieces(afterACommitWord);
        int start = 0;
        for (int at = 0; at <= text.length(); at++) {
            if (at == text.length() || joins(text.charAt(at))) {
                if (pieces.isLongWith(text.substring(start, at))) {
                    return true;
                }
                start = at + 1;
            }
        }
        return pieces.areMixed();
    }

    /** Whether {@code text} is, whole, written as a commit's hash is. */
    static boolean isACommit(String text) {
        return text.length() == COMMIT && Pieces.isHexadecimal(text);
    }

    /** What the pieces of a run say of it, read one by one. */
    private static final class Pieces {
        private final boolean afterACommitWord;
        private final StringBuilder unread = new StringBuilder();
        private boolean worded;
        private boolean keyed;
        private String before = "";

        Pieces(boolean afterACommitWord) {
            this.afterACommitWord = afterACommitWord;
        }

        /** Whether {@code piece}, the next one, is as long as a key on its own, and no word. */
        boolean isLongWith(String piece) {
            boolean commit = afterACommitWord && piece.length() == COMMIT;
            boolean digest = isHexadecimal(piece) && (commit || namesAHash(before));
            before = piece;
            if (digest) {
                return false;
            }
            if (isWords(piece)) {
                worded |= piece.length() > SHORT;
                return false;
            }
            keyed |= piece.length() > SHORT;
            unread.append(piece);
            return piece.length() >= Withholder.KEY_LENGTH;
        }

        /** Whether what is no word holds a capital, a small letter and a digit. */
        boolean areMixed() {
            boolean mixed =
                    unread.chars().anyMatch(Characters::isAsciiDigit)
                            && unread.chars().anyMatch(Drawn::isCapital)
                            && unread.chars().anyMatch(Pieces::isSmall);
            return mixed && (keyed || !worded);
        }

        /** Whether {@code piece} is the name of a hash, after which its digest stands. */
        private static boolean namesAHash(String piece) {
            String name = SettingNames.upper(piece);
            return name.equals("MD5")
                    || name.startsWith("SHA")
                            && name.length() > "SHA".length()
                            && name.chars().skip("SHA".length()).allMatch(Characters::isAsciiDigit);
        }

        /** Whether {@code piece} is written as a digest is, in small hexadecimal digits. */
        private static boolean isHexadecimal(String piece) {
            return piece.chars()
                    .allMatch(one -> Characters.isAsciiDigit(one) || 'a' <= one && one <= 'f');
        }

        /**
         * Whether {@code piece} is a number, a word in one case or with a capital first, or words
         * written together: those are three letters long on the average at the least, and what is
         * drawn at random changes case sooner.
         */
        private static boolean isWords(String piece) {
            int ends = piece.length();
            while (ends > 0 && Characters.isAsciiDigit(piece.charAt(ends - 1))) {
                ends--;
            }
            String letters = piece.substring(0, ends);
            int digits = piece.length() - ends;
            if (letters.isEmpty()) {
                return true;
            }
            if (letters.chars().anyMatch(Characters::isAsciiDigit)) {
                return false;
            }
            int words = SettingNames.words(letters).size();
            boolean joined =
                    letters.chars().anyMatch(Drawn::isCapital)
                            && letters.chars().anyMatch(Pieces::isSmall)
                            && letters.length() >= SHORT * words;
            return joined && digits <= MOST_NUMBER || digits == 0 && words == 1;
        }

        private static boolean isSmall(int character) {
            return 'a' <= character && character <= 'z';
        }
    }

    private static boolean joins(int character) {
        return JOINTS.indexOf(character) >= 0;
    }

    static boolean isCapital(int character) {
        return 'A' <= character && character <= 'Z';
    }
}
