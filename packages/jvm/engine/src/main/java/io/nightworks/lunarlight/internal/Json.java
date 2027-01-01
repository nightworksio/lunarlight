package io.nightworks.lunarlight.internal;

import io.nightworks.lunarlight.LunarlightException;
import java.math.BigDecimal;
import java.time.Instant;
import java.time.format.DateTimeParseException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * JSON as the engine writes and reads it, so the kit brings no parser of its own into an
 * application: an object is a map in its order, a list a list, a whole number a {@link Long} and
 * any other a {@link BigDecimal}, which keeps every digit.
 */
public final class Json {
    /** How deep a value may be: past what the engine answers, and short of a thread's stack. */
    private static final int MOST_DEPTH = 512;

    private static final BigDecimal MOST_WHOLE = BigDecimal.valueOf(Long.MAX_VALUE);

    private final String text;
    private int at;

    private Json(String text) {
        this.text = text;
    }

    /** The value of an answer of the engine's. One that is no JSON is a {@code fault}. */
    public static @Nullable Object read(String text) {
        try {
            return parse(text);
        } catch (IllegalArgumentException refused) {
            throw unread();
        }
    }

    /**
     * The value {@code text} writes.
     *
     * @throws IllegalArgumentException where it is not JSON; the message quotes nothing of it
     */
    public static @Nullable Object parse(String text) {
        Json reader = new Json(text);
        Object value = reader.value(0);
        reader.blank();
        if (reader.at != text.length()) {
            throw reader.malformed();
        }
        return value;
    }

    /**
     * The text of each member of the object {@code text} writes, as it is written there: a document
     * the engine wrote is passed on byte for byte, and nothing is made of what is in it, as a
     * million values are a million objects. Each of {@code names} is there.
     */
    public static Map<String, String> members(String text, String... names) {
        Map<String, String> members = new LinkedHashMap<>();
        try {
            Json reader = new Json(text);
            reader.blank();
            reader.expect("{");
            boolean ended = reader.taken('}');
            while (!ended) {
                reader.blank();
                reader.expect("\"");
                String name = reader.string();
                reader.blank();
                reader.expect(":");
                reader.blank();
                int start = reader.at;
                reader.pass();
                members.put(name, text.substring(start, reader.at));
                if (!reader.taken(',')) {
                    reader.expect("}");
                    ended = true;
                }
            }
        } catch (IllegalArgumentException refused) {
            throw unread();
        }
        if (!members.keySet().containsAll(Arrays.asList(names))) {
            throw unread();
        }
        return members;
    }

    /** The object {@code value} is. */
    @SuppressWarnings("unchecked")
    public static Map<String, @Nullable Object> object(@Nullable Object value) {
        if (value instanceof Map) {
            return (Map<String, @Nullable Object>) value;
        }
        throw unread();
    }

    /** The list {@code value} is. */
    @SuppressWarnings("unchecked")
    public static List<@Nullable Object> list(@Nullable Object value) {
        if (value instanceof List) {
            return (List<@Nullable Object>) value;
        }
        throw unread();
    }

    /** The text {@code value} is. */
    public static String text(@Nullable Object value) {
        if (value instanceof String) {
            return (String) value;
        }
        throw unread();
    }

    /** Each text of the list {@code value} is. */
    public static List<String> texts(@Nullable Object value) {
        return each(value, Json::text);
    }

    /** The two texts of the pair {@code value} is, such as a name and what it stands for. */
    public static List<String> pair(@Nullable Object value) {
        return sized(texts(value), 2);
    }

    /** {@code value}, where the engine owes an answer and none is a fault. */
    public static <T> T there(@Nullable T value) {
        if (value == null) {
            throw unread();
        }
        return value;
    }

    /** {@code items}, where the engine owes {@code size} of them: one less would pair wrong. */
    public static <T extends @Nullable Object> List<T> sized(List<T> items, int size) {
        if (items.size() != size) {
            throw unread();
        }
        return items;
    }

    /** {@code place}, where the engine owes one from {@code first} to {@code last}, both included. */
    public static int within(int place, int first, int last) {
        if (place < first || place > last) {
            throw unread();
        }
        return place;
    }

    /** What {@code made} makes of each item of the list {@code value} is. */
    public static <T> List<T> each(
            @Nullable Object value, Function<@Nullable Object, T> made) {
        List<T> all = new ArrayList<>();
        for (Object item : list(value)) {
            all.add(made.apply(item));
        }
        return Collections.unmodifiableList(all);
    }

    /** The number of 32 bits {@code value} is. */
    public static int count(@Nullable Object value) {
        long whole = whole(value);
        if ((int) whole != whole) {
            throw unread();
        }
        return (int) whole;
    }

    /** The bytes {@code value} writes in base64. */
    public static byte[] decoded(@Nullable Object value) {
        try {
            return Base64.getDecoder().decode(text(value));
        } catch (IllegalArgumentException refused) {
            throw unread();
        }
    }

    /** The instant {@code value} writes. */
    public static Instant instant(@Nullable Object value) {
        try {
            return Instant.parse(text(value));
        } catch (DateTimeParseException refused) {
            throw unread();
        }
    }

    /** The flag {@code value} is. */
    public static boolean flag(@Nullable Object value) {
        if (value instanceof Boolean) {
            return (Boolean) value;
        }
        throw unread();
    }

    /** The whole number {@code value} is. */
    public static long whole(@Nullable Object value) {
        if (value instanceof Long) {
            return (Long) value;
        }
        throw unread();
    }

    /** What is said of an answer that is not of its shape. */
    public static LunarlightException unread() {
        return new LunarlightException(
                LunarlightException.FAULT, "the engine answered what this package cannot read");
    }

    private IllegalArgumentException malformed() {
        return new IllegalArgumentException("malformed JSON at character " + at);
    }

    private void blank() {
        while (at < text.length() && " \t\n\r".indexOf(text.charAt(at)) >= 0) {
            at++;
        }
    }

    private char next() {
        if (at >= text.length()) {
            throw malformed();
        }
        return text.charAt(at++);
    }

    private void expect(String word) {
        if (!text.startsWith(word, at)) {
            throw malformed();
        }
        at += word.length();
    }

    private boolean taken(char mark) {
        blank();
        if (at < text.length() && text.charAt(at) == mark) {
            at++;
            return true;
        }
        return false;
    }

    private @Nullable Object value(int depth) {
        if (depth > MOST_DEPTH) {
            throw malformed();
        }
        blank();
        if (at >= text.length()) {
            throw malformed();
        }
        switch (text.charAt(at)) {
            case '{':
                at++;
                return fields(depth);
            case '[':
                at++;
                return items(depth);
            case '"':
                at++;
                return string();
            case 't':
                expect("true");
                return Boolean.TRUE;
            case 'f':
                expect("false");
                return Boolean.FALSE;
            case 'n':
                expect("null");
                return null;
            default:
                return number();
        }
    }

    private Map<String, @Nullable Object> fields(int depth) {
        Map<String, @Nullable Object> fields = new LinkedHashMap<>();
        if (taken('}')) {
            return Collections.unmodifiableMap(fields);
        }
        do {
            blank();
            expect("\"");
            String name = string();
            if (!taken(':')) {
                throw malformed();
            }
            fields.put(name, value(depth + 1));
        } while (taken(','));
        if (!taken('}')) {
            throw malformed();
        }
        return Collections.unmodifiableMap(fields);
    }

    private List<@Nullable Object> items(int depth) {
        List<@Nullable Object> items = new ArrayList<>();
        if (taken(']')) {
            return Collections.unmodifiableList(items);
        }
        do {
            items.add(value(depth + 1));
        } while (taken(','));
        if (!taken(']')) {
            throw malformed();
        }
        return Collections.unmodifiableList(items);
    }

    /** Goes past a value and makes nothing of it. */
    private void pass() {
        int open = 0;
        do {
            blank();
            char mark = next();
            if (mark == '"') {
                passText();
            } else if (mark == '{' || mark == '[') {
                open++;
            } else if (mark == '}' || mark == ']') {
                open--;
            } else if (open == 0) {
                at--;
                value(0);
            }
        } while (open > 0);
        if (open < 0) {
            throw malformed();
        }
    }

    /** Goes past the rest of a text whose opening mark was read. */
    private void passText() {
        for (char mark = next(); mark != '"'; mark = next()) {
            if (mark == '\\') {
                next();
            }
        }
    }

    private String string() {
        StringBuilder read = new StringBuilder();
        for (char mark = next(); mark != '"'; mark = next()) {
            read.append(mark == '\\' ? escaped() : mark);
        }
        return read.toString();
    }

    private char escaped() {
        char mark = next();
        switch (mark) {
            case '"':
            case '\\':
            case '/':
                return mark;
            case 'b':
                return '\b';
            case 'f':
                return '\f';
            case 'n':
                return '\n';
            case 'r':
                return '\r';
            case 't':
                return '\t';
            case 'u':
                int unit = 0;
                for (int digit = 0; digit < 4; digit++) {
                    int value = Character.digit(next(), 16);
                    if (value < 0) {
                        throw malformed();
                    }
                    unit = unit * 16 + value;
                }
                return (char) unit;
            default:
                throw malformed();
        }
    }

    private Object number() {
        int start = at;
        while (at < text.length() && "+-.eE0123456789".indexOf(text.charAt(at)) >= 0) {
            at++;
        }
        try {
            BigDecimal number = new BigDecimal(text.substring(start, at));
            if (number.signum() == 0 && text.charAt(start) == '-') {
                // Neither of the others has a nothing with a sign, which a message writes.
                return -0.0;
            }
            // The digits are counted first, as a number such as 1e999999999 is written out whole.
            boolean whole = number.scale() <= 0 && number.precision() - number.scale() <= 19;
            return whole && number.abs().compareTo(MOST_WHOLE) <= 0
                    ? (Object) number.longValueExact()
                    : number;
        } catch (NumberFormatException refused) {
            throw malformed();
        }
    }

    /** {@code value} as JSON: a map, a list, a text, a number, a flag or nothing. */
    public static String write(@Nullable Object value) {
        StringBuilder written = new StringBuilder();
        write(value, written);
        return written.toString();
    }

    private static void write(@Nullable Object value, StringBuilder into) {
        if (value instanceof Map) {
            into.append('{');
            String between = "";
            for (Map.Entry<?, ?> field : ((Map<?, ?>) value).entrySet()) {
                into.append(between);
                quoted((String) field.getKey(), into);
                into.append(':');
                write(field.getValue(), into);
                between = ",";
            }
            into.append('}');
        } else if (value instanceof List) {
            into.append('[');
            String between = "";
            for (Object item : (List<?>) value) {
                into.append(between);
                write(item, into);
                between = ",";
            }
            into.append(']');
        } else if (value instanceof String) {
            quoted((String) value, into);
        } else {
            into.append(value);
        }
    }

    private static void quoted(String text, StringBuilder into) {
        into.append('"');
        for (int place = 0; place < text.length(); place++) {
            char mark = text.charAt(place);
            if (mark == '"' || mark == '\\') {
                into.append('\\').append(mark);
            } else if (mark < ' ') {
                into.append(String.format("\\u%04x", (int) mark));
            } else {
                into.append(mark);
            }
        }
        into.append('"');
    }
}
