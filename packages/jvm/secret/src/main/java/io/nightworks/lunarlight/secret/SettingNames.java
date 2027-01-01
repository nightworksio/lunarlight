package io.nightworks.lunarlight.secret;

import io.nightworks.lunarlight.internal.Given;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import java.util.stream.Collectors;

/** Which settings hold a credential, told by their names. */
public final class SettingNames {
    /**
     * The words that name a credential itself. A setting called by one is secret, and a segment of
     * a path after one is the credential it names.
     */
    public static final List<String> CREDENTIAL_WORDS =
            Collections.unmodifiableList(
                    Arrays.asList(
                            "KEY", "PASS", "SECRET", "TOKEN", "PRIVATE", "CREDENTIAL", "BEARER"));

    /**
     * The words that name the account or the sign-in a credential belongs to. A setting called by
     * one is secret too, and a segment of a path after one is not withheld, since a path names
     * accounts and sign-ins by their routes.
     */
    public static final List<String> ACCOUNT_WORDS =
            Collections.unmodifiableList(Arrays.asList("AUTH", "USER", "SESSION", "COOKIE"));

    /**
     * The names that are a credential only as a word of their own, being too short to look for
     * inside a longer one: {@code SID} is a session cookie, and {@code INSIDE} is not one.
     */
    public static final List<String> WHOLE_WORDS =
            Collections.unmodifiableList(Arrays.asList("SID", "PHPSESSID"));

    /** The words that name a credential where a segment of a path holds one whole. */
    static final List<String> SEGMENT_WORDS = listed("PASSCODE", "PASSKEY");

    /**
     * The names of a credential, whole: after a segment that names one, what is one of these is a
     * name too, and anything else is the credential, though it ends in such a word.
     */
    static final List<String> KEY_NAMES =
            listed(
                    "access_key", "access_token", "api_key", "api_token", "auth_key",
                    "auth_token", "bearer", "bearer_token", "client_key", "client_secret",
                    "credential", "csrf_token", "device_token", "id_token", "key", "pass",
                    "passcode", "passkey", "passphrase", "passwd", "password",
                    "personal_access_token", "private", "private_key", "pwd", "refresh_token",
                    "secret", "secret_key", "session_token", "signing_key", "token",
                    "wachtwoord", "webhook_secret");

    private static final Set<String> PLAIN_KEY_NAMES =
            KEY_NAMES.stream().map(SettingNames::plain).collect(Collectors.toSet());

    /**
     * The segments after which forty hexadecimal digits are a commit's hash. Anywhere else they are
     * as likely a token, which several code hosts write so.
     */
    static final List<String> COMMIT_WORDS =
            listed(
                    "archive", "blame", "blob", "blobs", "check-runs", "commit", "commits",
                    "compare", "diff", "patch", "raw", "rev", "revision", "revisions", "statuses",
                    "tree", "trees");

    /**
     * What the name of a credential ends with, whatever it is for, without what parts it: {@code
     * DB_PASSWORD}, {@code githubToken}, {@code RAILS_MASTER_KEY}. An ending and not a word within,
     * so that {@code max_tokens} and {@code API_KEY_FILE} are none.
     */
    static final List<String> CREDENTIAL_ENDINGS =
            listed(
                    "PASSWORD", "PASSWD", "PWD", "WACHTWOORD", "PASSPHRASE", "SECRET", "TOKEN",
                    "APIKEY", "ACCESSKEY", "AUTHKEY", "PRIVATEKEY", "SECRETKEY", "SIGNINGKEY",
                    "SESSIONID", "ENCRYPTIONKEY", "MASTERKEY", "HMACKEY", "LICENSEKEY");

    /** The headers whose whole value is a credential, whatever it is written in. */
    public static final List<String> SECRET_HEADERS =
            Collections.unmodifiableList(
                    Arrays.asList("AUTHORIZATION", "PROXY-AUTHORIZATION", "COOKIE", "SET-COOKIE"));

    private SettingNames() {}

    private static List<String> listed(String... words) {
        return Collections.unmodifiableList(Arrays.asList(words));
    }

    /**
     * Whether the value of the setting {@code name} must be withheld where a configuration is
     * shown: its name holds a credential's or an account's word anywhere, read without its {@code
     * _}, {@code -} and spaces, or one of the whole words as a word of its own, whatever its case.
     */
    public static boolean isSecret(String name) {
        Given.here(name, "name");
        String joined = upper(plain(name));
        return holdsOne(joined, CREDENTIAL_WORDS)
                || holdsOne(joined, ACCOUNT_WORDS)
                || holdsWhole(upper(name));
    }

    /** Whether {@code segment} holds one of the words that name a credential anywhere. */
    static boolean holdsACredentialWord(String segment) {
        return holdsOne(upper(plain(segment)), CREDENTIAL_WORDS);
    }

    private static boolean holdsOne(String name, List<String> words) {
        for (String word : words) {
            if (name.contains(word)) {
                return true;
            }
        }
        return false;
    }

    private static boolean holdsWhole(String name) {
        int start = 0;
        for (int at = 0; at <= name.length(); at++) {
            if (at < name.length() && Characters.isAsciiAlphanumeric(name.charAt(at))) {
                continue;
            }
            if (WHOLE_WORDS.contains(name.substring(start, at))) {
                return true;
            }
            start = at + 1;
        }
        return false;
    }

    /**
     * {@code name} as a setting's name or a key is compared: in lower case, without the {@code _},
     * {@code -} and spaces that part its words.
     */
    public static String plain(String name) {
        Given.here(name, "name");
        StringBuilder plain = new StringBuilder();
        for (char one : name.toCharArray()) {
            if (one != '_' && one != '-' && one != ' ') {
                plain.append('A' <= one && one <= 'Z' ? (char) (one - 'A' + 'a') : one);
            }
        }
        return plain.toString();
    }

    /** {@code text} with its ASCII letters raised, since {@code toUpperCase} makes two of ß. */
    static String upper(String text) {
        char[] raised = text.toCharArray();
        for (int at = 0; at < raised.length; at++) {
            if ('a' <= raised[at] && raised[at] <= 'z') {
                raised[at] = (char) (raised[at] - 'a' + 'A');
            }
        }
        return new String(raised);
    }

    /** Whether {@code name} is a header whose whole value is a credential. */
    static boolean hidesTheLine(String name) {
        return SECRET_HEADERS.contains(upper(name));
    }

    /**
     * Whether a segment of a path names a credential, so the one after it is that credential: one
     * of its words does, whole. {@code /accessTokens/} does, and {@code /keyboard/} only holds the
     * letters.
     */
    static boolean namesAKey(String segment) {
        for (String word : words(segment)) {
            if (isCredential(upper(word))) {
                return true;
            }
        }
        return false;
    }

    /**
     * Whether {@code text} is the name of a credential, whole, and not a text that holds such a
     * word or ends in one. The placeholder of a route, {@code {key}}, is one too.
     */
    static boolean isAKeyName(String text) {
        boolean placed = text.length() > 1 && text.startsWith("{") && text.endsWith("}");
        String name = plain(placed ? text.substring(1, text.length() - 1) : text);
        return PLAIN_KEY_NAMES.contains(name)
                || name.endsWith("s")
                        && PLAIN_KEY_NAMES.contains(name.substring(0, name.length() - 1));
    }

    /** Whether forty hexadecimal digits after {@code segment} are a commit's hash. */
    static boolean namesACommit(String segment) {
        String name = upper(segment);
        return COMMIT_WORDS.stream().anyMatch(word -> upper(word).equals(name));
    }

    /** Whether a word in capitals, or the one it is the plural of, names a credential. */
    private static boolean isCredential(String word) {
        return isOneCredential(word)
                || word.endsWith("S") && isOneCredential(word.substring(0, word.length() - 1));
    }

    private static boolean isOneCredential(String word) {
        return CREDENTIAL_WORDS.contains(word)
                || SEGMENT_WORDS.contains(word)
                || CREDENTIAL_ENDINGS.stream().anyMatch(word::endsWith);
    }

    /**
     * The words of a segment, each in one case or with a capital first, so {@code APIKeys2} is
     * {@code API} and {@code Keys}. A letter outside ASCII is part of a word, and has no case.
     */
    static List<String> words(String segment) {
        List<String> words = new ArrayList<>();
        int at = 0;
        while (at < segment.length()) {
            int raised = at;
            while (raised < segment.length() && Drawn.isCapital(segment.charAt(raised))) {
                raised++;
            }
            int ends = raised;
            while (ends < segment.length() && isSmall(segment.charAt(ends))) {
                ends++;
            }
            if (ends == at) {
                at++;
                continue;
            }
            // The last capital of several opens the next word.
            int stops = raised - at > 1 && ends > raised ? raised - 1 : ends;
            words.add(segment.substring(at, stops));
            at = stops;
        }
        return words;
    }

    /** Whether a character of a segment's word is no capital. */
    private static boolean isSmall(char one) {
        return 'a' <= one && one <= 'z' || one >= 0x80;
    }
}
