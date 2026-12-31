package io.nightworks.lunarlight;

import io.nightworks.lunarlight.internal.Given;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Why a call of the kit's was refused.
 *
 * <p>Every refusal of every component is this one, and unchecked: what a call may be refused for is
 * its {@link #kind()}, the word every language has for it, and a caller that answers one kind
 * apart asks for that word. No message quotes what was handed over.
 */
public final class LunarlightException extends RuntimeException {
    private static final String DETAIL_NAME = "detail";

    /** What was handed over is not what the call takes. */
    public static final String REQUEST = "request";

    /** The engine broke off. What it held is gone, and the next call starts another. */
    public static final String FAULT = "fault";

    private static final long serialVersionUID = 1L;

    private final String kind;
    private final transient Map<String, Object> detail;
    private final transient @Nullable Map<String, @Nullable Object> said;

    /**
     * A refusal of {@code kind}, said as {@code message}, with what the engine says beside it.
     */
    public LunarlightException(String kind, String message, Map<String, Object> detail) {
        this(kind, message, detail, null);
    }

    /**
     * The same, with what the engine's error said in no language, or {@code null} where it is said
     * in words alone.
     */
    public LunarlightException(
            String kind,
            String message,
            Map<String, Object> detail,
            @Nullable Map<String, @Nullable Object> said) {
        super(message);
        Given.here(kind, "kind");
        Given.here(message, "message");
        Given.itself(detail, DETAIL_NAME);
        for (Map.Entry<String, Object> member : detail.entrySet()) {
            // What is within a value is the engine's to say, and may be null.
            Given.itself(member.getKey(), DETAIL_NAME);
            Given.itself(member.getValue(), DETAIL_NAME);
        }
        if (said != null) {
            for (String key : said.keySet()) {
                // A key of what was said names a part of it; its value may be null.
                Given.itself(key, "said");
            }
        }
        this.kind = kind;
        this.detail = Collections.unmodifiableMap(new LinkedHashMap<>(detail));
        this.said = said == null ? null : held(said);
    }

    /** A refusal that says nothing beside its message. */
    public LunarlightException(String kind, String message) {
        this(kind, message, Collections.emptyMap());
    }

    /** The word every language has for it, such as {@code not_a_playlist}. */
    public String kind() {
        return kind;
    }

    /**
     * Everything the engine says beside the message: each a text, a {@link Long}, a flag, or a list
     * or a map of those. None of it is a part of what was handed over, but for a name or a place.
     */
    public Map<String, Object> detail() {
        return detail == null ? Collections.emptyMap() : detail;
    }

    /**
     * What the engine's error said in no language, for a caller that says it in a language of its
     * own: {@code id}, the id of its message, and {@code arguments}, each private one {@code null}.
     * It is {@code null} where the error is said in words alone, and in an exception that was
     * serialised.
     */
    public @Nullable Map<String, @Nullable Object> said() {
        return said;
    }

    /** The number the engine says as {@code name}, such as the {@code line} it is about. */
    public @Nullable Long number(String name) {
        Given.here(name, "name");
        Object told = told(name);
        return told instanceof Long ? (Long) told : null;
    }

    /** The word the engine says as {@code name}, such as the {@code field} it is about. */
    public @Nullable String text(String name) {
        Given.here(name, "name");
        Object told = told(name);
        return told instanceof String ? (String) told : null;
    }

    // An exception that was serialised holds its kind and its message alone.
    private @Nullable Object told(String name) {
        return detail == null ? null : detail.get(name);
    }

    /** A copy of {@code said} that nobody changes, to its every map and list. */
    private static Map<String, @Nullable Object> held(Map<?, ?> said) {
        Map<String, @Nullable Object> held = new LinkedHashMap<>();
        for (Map.Entry<?, ?> member : said.entrySet()) {
            held.put(String.valueOf(member.getKey()), heldValue(member.getValue()));
        }
        return Collections.unmodifiableMap(held);
    }

    /** A copy of {@code value}, a map, a list or a value among what was said. */
    private static @Nullable Object heldValue(@Nullable Object value) {
        if (value instanceof Map) {
            return held((Map<?, ?>) value);
        }
        if (value instanceof List) {
            List<@Nullable Object> held = new ArrayList<>();
            for (Object item : (List<?>) value) {
                held.add(heldValue(item));
            }
            return Collections.unmodifiableList(held);
        }
        return value;
    }
}
