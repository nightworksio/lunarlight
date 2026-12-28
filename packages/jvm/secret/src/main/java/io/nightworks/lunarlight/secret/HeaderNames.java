package io.nightworks.lunarlight.secret;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.regex.Pattern;

/**
 * What the name of a header says of its value: that it is a credential, or a URL. The lists are the
 * crate {@code lunarlight-http}'s.
 */
final class HeaderNames {
    /** The headers whose value is a credential. */
    static final List<String> CREDENTIALS =
            listed(
                    "api-key", "apikey", "authorization", "cookie", "private-token",
                    "proxy-authorization", "set-cookie", "x-access-token", "x-amz-security-token",
                    "x-api-key", "x-auth-token", "x-goog-api-key", "x-vault-token");

    /** The headers that carry a credential, which no word of their name says. */
    static final List<String> NAMED = listed("openticket-identifier");

    /**
     * Words of a header's name that say its value is a credential, beside those that name one
     * anywhere, {@code token} and {@code key} among them. A number at the end of a word is none of
     * it.
     */
    static final List<String> WORDS =
            listed(
                    "assertion", "auth", "cookie", "csrf", "jwt", "mfa", "otp", "phpsessid",
                    "session", "sessionid", "sid", "signature", "ticket", "totp", "xsrf");

    /**
     * Last words of a header's name that say its value is a number, a time or a choice about the
     * credential named in front of them, as in {@code X-Token-Expires}. In front of its name they
     * say nothing, as the value of {@code X-Reset-Token} is a token, and nor do they in front of
     * another word: that of {@code X-Token-Reset-Code} is a code.
     */
    static final List<String> OPEN_WORDS =
            listed(
                    "algorithm", "allow", "count", "expires", "limit", "ratelimit", "remaining",
                    "reset", "status", "timestamp", "type", "used");

    /**
     * What may stand behind one of {@link #OPEN_WORDS} and say no more than it, as in {@code
     * X-Token-Expires-At}.
     */
    static final List<String> OPEN_ENDS = listed("after", "at", "in", "on");

    /**
     * What opens nothing though a word of it names a credential, as a header's name writes it, by
     * its whole words: the name of a request, of what a cache holds, of a key and of a handshake's
     * nonce, a key that is published or sorted by, how many tokens a model reads and writes, what a
     * signature covers, a vendor, and the choice about credentials of a request across origins.
     */
    static final List<String> OPEN_KEYS =
            listed(
                    "accept-signature", "access-control-allow-credentials", "auth0", "cache-key",
                    "completion-tokens", "idempotency-key", "input-tokens", "key-id", "max-tokens",
                    "output-tokens", "prompt-tokens", "public-key", "sec-web-socket-key",
                    "sec-websocket-key", "signature-input", "sort-key", "surrogate-key",
                    "total-tokens");

    /** The headers whose value is a URL, beside those the last word tells. */
    static final List<String> ADDRESSES =
            listed("azure-asyncoperation", "destination", "origin", "referer", "sourcemap");

    /**
     * The last word of a header's name that says its value is a URL or a path, as {@code
     * X-Original-URL} does.
     */
    static final List<String> ADDRESS_LAST_WORDS =
            listed("location", "path", "redirect", "uri", "url");

    /** Where a capital begins a word: behind a small letter or a digit. */
    private static final Pattern BEHIND_A_SMALL = Pattern.compile("(?<=[a-z0-9])(?=[A-Z])");

    /** Where one does behind two capitals: a small letter follows it. */
    private static final Pattern BEHIND_CAPITALS = Pattern.compile("(?<=[A-Z]{2})(?=[A-Z][a-z])");

    private static final Pattern RATE = Pattern.compile("rate-?limit");

    private HeaderNames() {}

    private static List<String> listed(String... names) {
        return Collections.unmodifiableList(Arrays.asList(names));
    }

    /** {@code name} as the lists write one: in lower case, and with {@code -} for {@code _}. */
    static String spelled(String name) {
        return lower(Characters.trimmed(name)).replace('_', '-');
    }

    /** {@code text} with its ASCII letters in lower case, whatever the language of the machine. */
    static String lower(String text) {
        char[] lowered = text.toCharArray();
        for (int at = 0; at < lowered.length; at++) {
            if (Drawn.isCapital(lowered[at])) {
                lowered[at] = (char) (lowered[at] - 'A' + 'a');
            }
        }
        return new String(lowered);
    }

    /**
     * The words of a header's name as the lists write them, cut where a capital begins a word too,
     * in the two ways one does. {@code X-SessionId} is {@code x-session-id} in both, for a capital
     * behind a small letter. For one behind two others, {@code X-OTPCode} is {@code x-otp-code} in
     * the second alone, and {@code X-JWTs} is {@code x-jwts} in the first alone: a header is
     * withheld where either says so. Behind one capital none begins a word, so {@code
     * X-OAuth-Scopes} holds no {@code auth}.
     */
    private static List<List<String>> cuts(String name) {
        String first = BEHIND_A_SMALL.matcher(name).replaceAll("-");
        String second = BEHIND_CAPITALS.matcher(first).replaceAll("-");
        return Arrays.asList(
                Arrays.asList(spelled(first).split("-", -1)),
                Arrays.asList(spelled(second).split("-", -1)));
    }

    /** Whether the value of the header {@code name} is a URL. */
    static boolean isAddress(String name) {
        return ADDRESSES.contains(spelled(name))
                || cuts(name).stream()
                        .map(words -> words.get(words.size() - 1))
                        .anyMatch(ADDRESS_LAST_WORDS::contains);
    }

    /** Whether the header {@code name} is an {@code Authorization}, whoever hands it on. */
    static boolean authorizes(String name) {
        return cuts(name).stream().anyMatch(HeaderNames::authorizes);
    }

    private static boolean authorizes(List<String> words) {
        return words.contains("authorization") || words.contains("authorizations");
    }

    /**
     * Whether what shows the header {@code name} withholds its value: it is one of the lists, or a
     * word of its name says so, whole, as a path's segment says it or as one of {@link #WORDS}
     * does: each vendor names its own. The few names that open nothing are {@link #OPEN_KEYS}, and
     * so is what one of {@link #OPEN_WORDS} at the end says is no credential, and a number of
     * {@code tokens} that a limit of a rate counts.
     */
    static boolean withholds(String name) {
        String whole = spelled(name);
        return CREDENTIALS.contains(whole)
                || NAMED.contains(whole)
                || cuts(name).stream().anyMatch(HeaderNames::namesOne);
    }

    /** Whether one of the words of a header's name says that its value is a credential. */
    private static boolean namesOne(List<String> cut) {
        if (authorizes(cut)) {
            return true;
        }
        boolean rated = RATE.matcher(String.join("-", cut)).find();
        List<String> words = new ArrayList<>(cut);
        words.removeIf(String::isEmpty);
        boolean[] open = open(words);
        for (int at = 0; at < words.size(); at++) {
            if (!open[at] && says(words, at, rated)) {
                return !endsOpen(words);
            }
        }
        return false;
    }

    /**
     * Whether the word at {@code at} of a header's name names a credential. A limit of a rate
     * counts {@code tokens}, but for those that are named, as access tokens are.
     */
    private static boolean says(List<String> words, int at, boolean rated) {
        String word = words.get(at);
        if (rated
                && word.equals("tokens")
                && !(at > 0 && SettingNames.isAKeyName(words.get(at - 1) + "-" + word))) {
            return false;
        }
        int ends = word.length();
        while (ends > 0 && Characters.isAsciiDigit(word.charAt(ends - 1))) {
            ends--;
        }
        String plain = word.substring(0, ends);
        String one = plain.endsWith("s") ? plain.substring(0, ends - 1) : plain;
        return SettingNames.namesAKey(word) || WORDS.contains(one);
    }

    /** Which of {@code words} are those of one of {@link #OPEN_KEYS}. */
    private static boolean[] open(List<String> words) {
        boolean[] open = new boolean[words.size()];
        for (String key : OPEN_KEYS) {
            List<String> held = Arrays.asList(key.split("-"));
            for (int at = 0; at + held.size() <= words.size(); at++) {
                if (words.subList(at, at + held.size()).equals(held)) {
                    Arrays.fill(open, at, at + held.size(), true);
                }
            }
        }
        return open;
    }

    /**
     * Whether {@code words}, which hold one, end with one of {@link #OPEN_WORDS}, whichever of
     * {@link #OPEN_ENDS} stands behind it.
     */
    private static boolean endsOpen(List<String> words) {
        int last = words.size() - 1;
        int says = OPEN_ENDS.contains(words.get(last)) ? last - 1 : last;
        return says >= 0 && OPEN_WORDS.contains(words.get(says));
    }
}
