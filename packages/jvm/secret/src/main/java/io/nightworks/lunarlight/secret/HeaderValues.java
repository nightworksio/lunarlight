package io.nightworks.lunarlight.secret;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;

/**
 * The values of headers as they are shown, as the crate {@code lunarlight-http} shows them. A
 * caller may give an {@code Authorization} as plain text, and by its header's name it is known for
 * a credential. What says how it is sent, such as {@code Bearer }, stays.
 */
final class HeaderValues {
    /**
     * The schemes an {@code Authorization} is written in. What stands first in one of another
     * scheme may be the credential itself, so nothing of it is shown.
     */
    static final List<String> SCHEMES =
            Collections.unmodifiableList(
                    Arrays.asList(
                            "ApiKey", "AWS", "AWS4-HMAC-SHA256", "Basic", "Bearer", "Bot",
                            "Concealed", "Digest", "DPoP", "GenieKey", "GNAP", "GoogleLogin",
                            "Hawk", "HMAC", "HOBA", "Key", "Klaviyo-API-Key", "MAC", "Mutual",
                            "Negotiate", "NTLM", "OAuth", "PrivateToken", "SCRAM-SHA-1",
                            "SCRAM-SHA-256", "SharedAccessSignature", "SharedKey", "SharedKeyLite",
                            "Signature", "Splunk", "SSWS", "Token", "vapid", "Zoho-oauthtoken"));

    /**
     * The longest name a marker has, in characters: what follows the front of one and does not end
     * within them is text.
     */
    static final int LONGEST_MARKER_NAME = 128;

    /** What parts a URL from what is around it in a text, beside white space. */
    private static final String AROUND_A_URL = "\"'<>";

    private final SubProtocols protocols = new SubProtocols();

    /** The value of the header {@code name} as it is shown, after those read before it. */
    String shown(String name, SecretText value) {
        String bare = value.redactedWith(secret -> Secret.REDACTED);
        if (HeaderNames.isAddress(name)) {
            return address(bare);
        }
        switch (HeaderNames.spelled(name)) {
            case "link":
                return Links.shown(bare);
            case "refresh":
                return Refresh.shown(bare);
            case "sec-websocket-protocol":
                return protocols.shown(bare);
            default:
                break;
        }
        if (HeaderNames.authorizes(name)) {
            return authorization(value.toString());
        }
        if (HeaderNames.withholds(name)) {
            return masked(name, value.toString());
        }
        String shown = isUrl(bare) ? address(bare) : urlsWithin(bare);
        return shown.equals(bare) ? value.toString() : shown;
    }

    /** The white space of a header's grammar. */
    static boolean isBlank(int character) {
        return character == ' ' || character == '\t';
    }

    /** Whether {@code text}, of no {@code /}, reads as a key: it is read as a path of a segment. */
    static boolean isKey(String text) {
        String segment = "/" + text;
        return !Withholder.STANDARD.pathWithoutCredentials(segment).equals(segment);
    }

    /**
     * A URL, in which every secret is a marker, as one is shown. One with white space within it is
     * no URL, and what it holds is withheld.
     */
    static String address(String url) {
        return holdsWhite(Characters.trimmed(url))
                ? Secret.REDACTED
                : Withholder.STANDARD.urlWithoutCredentials(url);
    }

    /**
     * A word of a text, as a URL is shown where it is one: it holds a {@code ://}, or a query with
     * a parameter in it.
     */
    static String shownWord(String word) {
        int query = word.indexOf('?');
        boolean asked = query >= 0 && word.indexOf('=', query) >= 0;
        return asked || word.contains("://") ? address(word) : word;
    }

    private static boolean holdsWhite(String text) {
        return Characters.indexOr(text, Characters::isWhite) < text.length();
    }

    /** Whether {@code value} is, whole, a URL, or a path with a query. */
    private static boolean isUrl(String value) {
        int scheme = value.indexOf("://");
        boolean opens =
                scheme > 0 && Login.isScheme(value.substring(0, scheme))
                        || value.startsWith("/") && value.contains("?");
        return opens && !holdsWhite(value);
    }

    /**
     * {@code value}, a text, with each URL in it as a URL is shown. What parts one from what is
     * around it is white space, a quote, a {@code <} or a {@code >}, none of which a URL holds. A
     * {@code ,} or a {@code ;} may be a part of its query, and goes with it.
     */
    private static String urlsWithin(String value) {
        StringBuilder shown = new StringBuilder();
        int start = 0;
        // Each of them is one unit of UTF-16.
        for (int at = 0; at < value.length(); at++) {
            char one = value.charAt(at);
            if (Characters.isWhite(one) || AROUND_A_URL.indexOf(one) >= 0) {
                shown.append(shownWord(value.substring(start, at))).append(one);
                start = at + 1;
            }
        }
        return shown.append(shownWord(value.substring(start))).toString();
    }

    /**
     * The value of an {@code Authorization} with its credential withheld, and all of it where it
     * opens with none of the schemes. A marker that stands there stays.
     */
    private static String authorization(String value) {
        int space = value.indexOf(' ');
        if (space >= 0) {
            String scheme = SettingNames.upper(value.substring(0, space));
            if (SCHEMES.stream().anyMatch(one -> SettingNames.upper(one).equals(scheme))) {
                return after(value, ' ');
            }
        }
        return hidden(value);
    }

    /**
     * The value of a header that carries a credential with a marker in place of it: a cookie's name
     * stays, and so does what follows its value.
     */
    private static String masked(String name, String value) {
        switch (HeaderNames.lower(name)) {
            case "set-cookie":
                int ends = value.indexOf(';');
                return ends < 0
                        ? after(value, '=')
                        : after(value.substring(0, ends), '=') + value.substring(ends);
            case "cookie":
                String[] cookies = value.split(";", -1);
                for (int at = 0; at < cookies.length; at++) {
                    cookies[at] = after(cookies[at], '=');
                }
                return String.join(";", cookies);
            default:
                return hidden(value);
        }
    }

    /**
     * {@code value} with what follows its first {@code sign} withheld, or all of it without one.
     */
    private static String after(String value, char sign) {
        int held = value.indexOf(sign) + 1;
        return value.substring(0, held) + hidden(value.substring(held));
    }

    private static String hidden(String held) {
        return held.isEmpty() || isMarker(held) ? held : Secret.REDACTED;
    }

    /** Whether {@code text} is what a secret is shown as, named or not, and nothing else. */
    private static boolean isMarker(String text) {
        String front = Secret.REDACTED.substring(0, Secret.REDACTED.length() - 1) + ":";
        if (text.equals(Secret.REDACTED)) {
            return true;
        }
        if (!text.startsWith(front) || !text.endsWith("]") || text.length() == front.length() + 1) {
            return false;
        }
        String name = text.substring(front.length(), text.length() - 1);
        return name.codePointCount(0, name.length()) <= LONGEST_MARKER_NAME
                && name.indexOf(']') < 0
                && !holdsWhite(name);
    }
}
