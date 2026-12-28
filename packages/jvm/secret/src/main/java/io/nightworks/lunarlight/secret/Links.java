package io.nightworks.lunarlight.secret;

import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.function.IntPredicate;
import org.jspecify.annotations.Nullable;

/** The value of a {@code Link}, read by RFC 8288 from its start on. */
final class Links {
    private static final String TOKEN_SIGNS = "!#$%&'*+.^_`|~-";

    private final String value;
    private final StringBuilder shown = new StringBuilder();
    private int at;

    private Links(String value) {
        this.value = value;
    }

    /**
     * {@code value} with the target of each link and each parameter that holds a URL shown as a URL
     * is, and nothing of it where it is no list of links: where a credential stands is not told
     * then.
     */
    static String shown(String value) {
        Links links = new Links(value);
        return links.areRead() ? links.shown.toString() : Secret.REDACTED;
    }

    private boolean areRead() {
        while (true) {
            // An empty element of a list is passed over.
            shown.append(taken(one -> HeaderValues.isBlank(one) || one == ','));
            if (at == value.length()) {
                return true;
            }
            if (!takes('<')) {
                return false;
            }
            String target = taken(one -> one != '>');
            if (!takes('>')) {
                return false;
            }
            shown.append('<').append(HeaderValues.address(target)).append('>');
            if (!areParametersRead()) {
                return false;
            }
        }
    }

    /** Whether what follows a target is parameters, up to the next link or the end. */
    private boolean areParametersRead() {
        while (true) {
            shown.append(taken(HeaderValues::isBlank));
            if (at == value.length() || value.charAt(at) == ',') {
                return true;
            }
            if (!takes(';')) {
                return false;
            }
            shown.append(';').append(taken(HeaderValues::isBlank));
            if (!isParameterRead()) {
                return false;
            }
        }
    }

    private boolean isParameterRead() {
        String name = taken(Links::isOfAToken);
        shown.append(name).append(taken(HeaderValues::isBlank));
        if (!takes('=')) {
            char next = at < value.length() ? value.charAt(at) : ';';
            return !name.isEmpty() || next == ';' || next == ',';
        }
        if (name.isEmpty()) {
            return false;
        }
        shown.append('=').append(taken(HeaderValues::isBlank));
        if (!takes('"')) {
            String held =
                    taken(one -> !HeaderValues.isBlank(one) && ";,\"".indexOf(one) < 0);
            shown.append(parameter(name, held));
            return true;
        }
        int closes = closing();
        if (closes < 0) {
            return false;
        }
        shown.append('"').append(parameter(name, value.substring(at, closes))).append('"');
        at = closes + 1;
        return true;
    }

    /**
     * Where the quote is that closes the text from here on, the first that no backslash stands in
     * front of, or below zero.
     */
    private int closing() {
        int next = at;
        while (next < value.length()) {
            char one = value.charAt(next);
            if (one == '"') {
                return next;
            }
            // What stands after a backslash closes nothing.
            next += one == '\\' ? 2 : 1;
        }
        return -1;
    }

    /** What is from here on that {@code wanted} takes, which is passed. */
    private String taken(IntPredicate wanted) {
        int from = at;
        while (at < value.length() && wanted.test(value.charAt(at))) {
            at++;
        }
        return value.substring(from, at);
    }

    /** Whether {@code sign} stands here, which is passed. */
    private boolean takes(char sign) {
        boolean stands = at < value.length() && value.charAt(at) == sign;
        at += stands ? 1 : 0;
        return stands;
    }

    /** Whether a character may stand in the name of a parameter. */
    private static boolean isOfAToken(int one) {
        return Characters.isAsciiAlphanumeric(one) || TOKEN_SIGNS.indexOf(one) >= 0;
    }

    /**
     * The value of a link's parameter as it is shown: {@code anchor} is a URL, and so may each word
     * of another be. One whose name says it is a credential is withheld, and so is one written with
     * escapes, by a backslash or as RFC 8187 has it after a {@code *}, where it would lose
     * something written without them.
     */
    private static String parameter(String name, String held) {
        if (SettingNames.namesAKey(name)) {
            return Secret.REDACTED;
        }
        boolean extended = name.endsWith("*");
        String plain = extended ? name.substring(0, name.length() - 1) : name;
        boolean anchor = HeaderNames.lower(plain).equals("anchor");
        if (!extended && held.indexOf('\\') < 0) {
            return parameter(anchor, held);
        }
        String read = extended ? percentDecoded(held) : held.replace("\\", "");
        return read != null && parameter(anchor, read).equals(read) ? held : Secret.REDACTED;
    }

    private static String parameter(boolean anchor, String text) {
        if (anchor) {
            return HeaderValues.address(text);
        }
        String[] words = text.split(" ", -1);
        for (int place = 0; place < words.length; place++) {
            words[place] = HeaderValues.shownWord(words[place]);
        }
        return String.join(" ", words);
    }

    /**
     * What {@code text} stands for, every byte of it, or none where an escape in it is none, or
     * what it stands for is no UTF-8.
     */
    private static @Nullable String percentDecoded(String text) {
        ByteArrayOutputStream read = new ByteArrayOutputStream();
        int start = 0;
        for (int sign = text.indexOf('%'); sign >= 0; sign = text.indexOf('%', start)) {
            int high = sign + 2 < text.length() ? hex(text.charAt(sign + 1)) : -1;
            int low = sign + 2 < text.length() ? hex(text.charAt(sign + 2)) : -1;
            if (high < 0 || low < 0) {
                return null;
            }
            write(text.substring(start, sign), read);
            read.write(high * 16 + low);
            start = sign + 3;
        }
        write(text.substring(start), read);
        try {
            ByteBuffer bytes = ByteBuffer.wrap(read.toByteArray());
            return StandardCharsets.UTF_8.newDecoder().decode(bytes).toString();
        } catch (CharacterCodingException none) {
            return null;
        }
    }

    private static void write(String text, ByteArrayOutputStream into) {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        into.write(bytes, 0, bytes.length);
    }

    /** The number a hexadecimal digit is, or below zero for another character. */
    private static int hex(char one) {
        return one < 0x80 ? Character.digit(one, 16) : -1;
    }
}
