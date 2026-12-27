package io.nightworks.lunarlight.internal;

import java.util.Locale;
import org.jspecify.annotations.Nullable;

/** A constant as every language writes it: {@code TIMED_OUT} is {@code timed_out}. */
public final class Word {
    private Word() {}

    /** The word of {@code constant}. */
    public static String of(Enum<?> constant) {
        return constant.name().toLowerCase(Locale.ROOT);
    }

    /**
     * The constant among {@code all} the engine wrote as {@code word}. They are handed over, and
     * not looked for by their class, which an application that is shrunk has no more.
     */
    public static <E extends Enum<E>> E read(E[] all, @Nullable Object word) {
        String name = Json.text(word).toUpperCase(Locale.ROOT);
        for (E constant : all) {
            if (constant.name().equals(name)) {
                return constant;
            }
        }
        throw Json.unread();
    }
}
