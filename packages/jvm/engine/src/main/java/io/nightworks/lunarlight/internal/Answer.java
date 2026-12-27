package io.nightworks.lunarlight.internal;

import java.util.List;
import java.util.Map;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * An object the engine answered. A member that is not there, or is not what it should be, is a
 * {@code fault}, and never read as none, as nothing or as false: a list of addresses that went
 * missing is not a connection that is held to no address.
 */
public final class Answer {
    private final Map<String, @Nullable Object> members;

    private Answer(Map<String, @Nullable Object> members) {
        this.members = members;
    }

    /** The object {@code value} is. */
    public static Answer of(@Nullable Object value) {
        return new Answer(Json.object(value));
    }

    /** The question {@code asked}, which the host's {@code port} answers to {@code call}. */
    public static Answer asked(String asked, String port, String call) {
        Answer question = of(Json.read(asked));
        if (!port.equals(question.text("port")) || !call.equals(question.text("call"))) {
            throw Json.unread();
        }
        return question;
    }

    /** What {@code read} reads the member {@code name} as, which may be null, or none. */
    public <T> @Nullable T orNone(String name, Function<Object, T> read) {
        Object value = members.get(name);
        if (value == null && !members.containsKey(name)) {
            throw Json.unread();
        }
        return value == null ? null : read.apply(value);
    }

    /** What {@code read} reads the member {@code name} as, which may be left out, or none. */
    public <T> @Nullable T omissible(String name, Function<Object, T> read) {
        Object value = members.get(name);
        return value == null ? null : read.apply(value);
    }

    /** What {@code read} reads the member {@code name} as. */
    public <T> T read(String name, Function<Object, T> read) {
        T value = orNone(name, read);
        if (value == null) {
            throw Json.unread();
        }
        return value;
    }

    /** The text {@code name} is. */
    public String text(String name) {
        return read(name, Json::text);
    }

    /** The text {@code name} is, or none where it is null. */
    public @Nullable String textOrNone(String name) {
        return orNone(name, Json::text);
    }

    /** The number of 32 bits {@code name} is. */
    public int count(String name) {
        return read(name, Json::count);
    }

    /** The whole number {@code name} is. */
    public long whole(String name) {
        return read(name, Json::whole);
    }

    /** The flag {@code name} is. */
    public boolean flag(String name) {
        return read(name, Json::flag);
    }

    /** The word {@code name} is, as the constant it is among {@code all}. */
    public <E extends Enum<E>> E word(String name, E[] all) {
        return read(name, word -> Word.read(all, word));
    }

    /** What {@code read} reads each item of the list {@code name} as. */
    public <T> List<T> each(String name, Function<@Nullable Object, T> read) {
        return read(name, list -> Json.each(list, read));
    }

    /** The object {@code name} is. */
    public Answer object(String name) {
        return read(name, Answer::of);
    }

    /** Its members, for what hands an object on as it is. */
    public Map<String, @Nullable Object> members() {
        return members;
    }
}
