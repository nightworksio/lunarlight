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

    /** What parts the parts of a sub-protocol. */
    private static final String PARTS = ".:=";

    /** What parts the words of a part. */
    private static final String JOINTS = "-_";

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
            return name;
        }
        boolean after = afterAName;
        afterAName = false;
        if (after && !isAName(name)) {
            return Secret.REDACTED;
        }
        int held = heldAfterAName(name);
        if (held >= 0) {
            // A name at its end may still announce the next.
            afterAName = announces(name.substring(lastSign(name) + 1));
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
        int start = 0;
        int joined = -1;
        boolean mixed = false;
        for (int at = ends(name, 0, PARTS + JOINTS); ; at = ends(name, start, PARTS + JOINTS)) {
            String word = name.substring(start, at);
            // The sign in front of the name stays.
            int stops = mixed ? start - 1 : joined;
            if (announces(word)) {
                return stops < 0 ? name : Secret.REDACTED + name.substring(stops);
            }
            if (at == name.length()) {
                return name;
            }
            mixed |= isMixed(word);
            boolean joins = name.charAt(at) == ':' || name.charAt(at) == '=';
            joined = joins ? at : joined;
            start = at + 1;
        }
    }

    /** Whether a word holds letters and digits, and is no version, as {@code v2} is. */
    private static boolean isMixed(String word) {
        boolean versioned = word.startsWith("v") || word.startsWith("V");
        String number = versioned ? word.substring(1) : word;
        return number.chars().anyMatch(Characters::isAsciiDigit)
                && !number.chars().allMatch(Characters::isAsciiDigit);
    }

    /** Where in {@code text} the word that starts at {@code from} ends, at one of {@code signs}. */
    private static int ends(String text, int from, String signs) {
        int at = from;
        while (at < text.length() && signs.indexOf(text.charAt(at)) < 0) {
            at++;
        }
        return at;
    }

    /** Where the last sign of {@code name} is, or below zero. */
    private static int lastSign(String name) {
        int at = name.length() - 1;
        while (at >= 0 && (PARTS + JOINTS).indexOf(name.charAt(at)) < 0) {
            at--;
        }
        return at;
    }

    /**
     * Where in a sub-protocol the credential begins that a part of it announces, or below zero
     * where none does, or where it announces the next one. {@code openai-api-key} and {@code
     * session-refresh-token} are names to their end.
     */
    private static int heldAfterAName(String name) {
        int start = 0;
        while (start <= name.length()) {
            int stops = ends(name, start, PARTS);
            String part = name.substring(start, stops);
            int from = 0;
            while (from <= part.length()) {
                int at = ends(part, from, JOINTS);
                if (announces(part.substring(from, at))) {
                    if (at < part.length() && !goesOnAsAName(part.substring(at + 1))) {
                        return start + at + 1;
                    }
                    return stops < name.length() ? stops + 1 : -1;
                }
                from = at + 1;
            }
            start = stops + 1;
        }
        return -1;
    }

    /**
     * Whether {@code more}, the words joined to one that announces a credential, are a part of its
     * name: such names, of which the last may be of several words.
     */
    private static boolean goesOnAsAName(String more) {
        int start = 0;
        int at = ends(more, 0, JOINTS);
        while (at < more.length() && isAName(more.substring(start, at))) {
            start = at + 1;
            at = ends(more, start, JOINTS);
        }
        return isAName(more.substring(start));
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
