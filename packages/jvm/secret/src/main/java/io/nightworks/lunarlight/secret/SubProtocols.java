package io.nightworks.lunarlight.secret;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;

/**
 * The sub-protocols of a {@code Sec-WebSocket-Protocol} as they are shown, read one after another.
 * Some services take a credential as one, since a browser sends no header of its own: after a name
 * that says so, {@code api-key.<key>}, {@code token-<token>} or {@code access_token, <token>}, or
 * as it is. The lines of the header are one list, so the credential may stand in another line than
 * its name.
 */
final class SubProtocols {
    /** What a sub-protocol announces a credential by, beside a credential's name. */
    static final List<String> NAMES =
            Collections.unmodifiableList(
                    Arrays.asList("auth", "authorization", "jwt", "session", "ticket"));

    /** What parts the parts of a sub-protocol, as {@code split} reads it. */
    private static final String PARTS = "[.:=]";

    /** What parts the words of a part. */
    private static final String JOINTS = "[-_]";

    /** What parts the words of a sub-protocol, whichever part they are of. */
    private static final String SIGNS = "[.:=_-]";

    private static final int NONE = -1;

    /** Whether the last sub-protocol names a credential, which the next is. */
    private boolean afterAName;

    /** The value of the header, a list, with each shown in its place. */
    String shown(String value) {
        String[] elements = value.split(",", -1);
        for (int at = 0; at < elements.length; at++) {
            String element = elements[at];
            int start = 0;
            int end = element.length();
            while (start < end && HeaderValues.isBlank(element.charAt(start))) {
                start++;
            }
            while (end > start && HeaderValues.isBlank(element.charAt(end - 1))) {
                end--;
            }
            elements[at] =
                    element.substring(0, start)
                            + offered(element.substring(start, end))
                            + element.substring(end);
        }
        return String.join(",", elements);
    }

    /** The next one as it is shown. An empty one is none, and is passed over. */
    private String offered(String name) {
        if (name.isEmpty()) {
            return "";
        }
        boolean after = afterAName;
        afterAName = false;
        if (after && !isAName(name)) {
            return Secret.REDACTED;
        }
        int held = heldAfterAName(name);
        if (held != NONE) {
            // A name at its end may still announce the next.
            String[] words = name.split(SIGNS, -1);
            afterAName = announces(words[words.length - 1]);
            // What stands in front may hold a key of its own.
            String front = name.substring(0, held);
            return HeaderValues.isKey(front)
                    ? Secret.REDACTED
                    : withoutFront(front) + Secret.REDACTED;
        }
        if (HeaderValues.isKey(name)) {
            return Secret.REDACTED;
        }
        afterAName = announces(name);
        return afterAName ? withoutFront(name) : name;
    }

    /**
     * A sub-protocol that names a credential, with what stands in front of that name withheld where
     * it may be the credential itself: a {@code :} or a {@code =} stands behind it, as in {@code
     * given:token} and {@code given:access-token}, or a word of it holds letters and digits, as
     * {@code hunter2} does, and is no version. {@code openai-api-key} is shown whole.
     */
    private static String withoutFront(String name) {
        int front = 0;
        int joined = NONE;
        boolean mixed = false;
        for (String word : name.split(SIGNS, -1)) {
            // What names a credential does by one of its words, so there is always one.
            if (announces(word)) {
                break;
            }
            mixed |= isMixed(word);
            int sign = front + word.length();
            joined = ":=".indexOf(name.charAt(sign)) >= 0 ? sign : joined;
            front = sign + 1;
        }
        // The sign in front of the name stays.
        int stops = mixed ? front - 1 : joined;
        return stops == NONE ? name : Secret.REDACTED + name.substring(stops);
    }

    /** Whether a word holds letters and digits, and is no version, as {@code v2} is. */
    private static boolean isMixed(String word) {
        boolean versioned = word.startsWith("v") || word.startsWith("V");
        String number = versioned ? word.substring(1) : word;
        return number.chars().anyMatch(Characters::isAsciiDigit)
                && !number.chars().allMatch(Characters::isAsciiDigit);
    }

    /**
     * Where in a sub-protocol the credential begins that a part of it announces, or {@code
     * NONE} where none does, or where it announces the next one. {@code openai-api-key} and {@code
     * session-refresh-token} are names to their end.
     */
    private static int heldAfterAName(String name) {
        int start = 0;
        for (String part : name.split(PARTS, -1)) {
            int stops = start + part.length();
            int at = start;
            for (String word : part.split(JOINTS, -1)) {
                at += word.length() + 1;
                if (announces(word)) {
                    // Nothing is joined to the last word of a part.
                    if (at <= stops && !goesOnAsAName(name.substring(at, stops))) {
                        return at;
                    }
                    return stops < name.length() ? stops + 1 : NONE;
                }
            }
            start = stops + 1;
        }
        return NONE;
    }

    /**
     * Whether {@code more}, the words joined to one that announces a credential, are a part of its
     * name: such names, of which the last may be of several words.
     */
    private static boolean goesOnAsAName(String more) {
        int start = 0;
        for (String word : more.split(JOINTS, -1)) {
            if (!isAName(word)) {
                return isAName(more.substring(start));
            }
            start += word.length() + 1;
        }
        return true;
    }

    /** Whether a word of {@code text} says that a credential follows. */
    private static boolean announces(String text) {
        if (SettingNames.namesAKey(text)) {
            return true;
        }
        for (String word : HeaderNames.lower(text).split("[^a-z0-9]+")) {
            if (NAMES.contains(word)) {
                return true;
            }
        }
        return false;
    }

    /** Whether {@code text} is, whole, what announces a credential. */
    private static boolean isAName(String text) {
        return SettingNames.isAKeyName(text) || NAMES.contains(HeaderNames.lower(text));
    }
}
