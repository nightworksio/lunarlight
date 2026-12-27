package io.nightworks.lunarlight;

import io.nightworks.lunarlight.internal.Given;
import java.util.Collections;
import java.util.LinkedHashMap;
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

    /**
     * A refusal of {@code kind}, said as {@code message}, with what the engine says beside it.
     */
    public LunarlightException(String kind, String message, Map<String, Object> detail) {
        super(message);
        Given.here(kind, "kind");
        Given.here(message, "message");
        Given.itself(detail, DETAIL_NAME);
        for (Map.Entry<String, Object> member : detail.entrySet()) {
            // What is within a value is the engine's to say, and may be null.
            Given.itself(member.getKey(), DETAIL_NAME);
            Given.itself(member.getValue(), DETAIL_NAME);
        }
        this.kind = kind;
        this.detail = Collections.unmodifiableMap(new LinkedHashMap<>(detail));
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

    /** The number the engine says as {@code name}, such as the {@code line} it is about. */
    public @Nullable Long number(String name) {
        Given.here(name, "name");
        Object said = said(name);
        return said instanceof Long ? (Long) said : null;
    }

    /** The word the engine says as {@code name}, such as the {@code field} it is about. */
    public @Nullable String text(String name) {
        Given.here(name, "name");
        Object said = said(name);
        return said instanceof String ? (String) said : null;
    }

    // An exception that was serialised holds its kind and its message alone.
    private @Nullable Object said(String name) {
        return detail == null ? null : detail.get(name);
    }
}
