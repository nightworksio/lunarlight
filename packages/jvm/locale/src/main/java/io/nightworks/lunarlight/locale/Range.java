package io.nightworks.lunarlight.locale;

import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import java.nio.charset.StandardCharsets;
import org.jspecify.annotations.Nullable;

/** What someone asks for: a language tag, or a pattern of one, such as {@code de-*-DE}. */
public final class Range {
    private static final String FREE = "lunarlight_range_free";

    private final String text;

    private Range(String text) {
        this.text = text;
    }

    /**
     * The range {@code text} writes.
     *
     * @throws io.nightworks.lunarlight.LunarlightException as {@link Tag#parse(String)} refuses a
     *     tag
     */
    public static Range parse(String text) {
        Given.here(text, "text");
        return parse(text.getBytes(StandardCharsets.UTF_8));
    }

    /** The same of a text as it arrived. */
    public static Range parse(byte[] text) {
        Given.here(text, "text");
        return FullEngine.run(
                frame -> made(frame, frame.call("lunarlight_range_parse").bytes(text)));
    }

    /** The range that asks for {@code tag} and what is more specific. */
    public static Range of(Tag tag) {
        Given.here(tag, "tag");
        return FullEngine.run(frame -> made(frame, tag.call(frame, "lunarlight_range_of")));
    }

    private static Range made(Frame frame, Frame.Call call) {
        int range = frame.owned(call, FREE);
        return new Range(frame.call("lunarlight_range_text").owned(range).answered());
    }

    /** Whether it matches {@code tag}, by extended filtering (RFC 4647, section 3.3.2). */
    public boolean matches(Tag tag) {
        Given.here(tag, "tag");
        return FullEngine.run(
                frame -> {
                    int range =
                            frame.owned(frame.call("lunarlight_range_parse").text(text), FREE);
                    return tag.after(frame, frame.call("lunarlight_range_matches").owned(range))
                            .holds();
                });
    }

    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof Range && text.equals(((Range) other).text);
    }

    @Override
    public int hashCode() {
        return text.hashCode();
    }

    /** The range as it is written. */
    @Override
    public String toString() {
        return text;
    }
}
