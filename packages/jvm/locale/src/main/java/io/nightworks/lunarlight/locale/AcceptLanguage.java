package io.nightworks.lunarlight.locale;

import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * What an {@code Accept-Language} header asks for. It is never refused: an entry that cannot be
 * read, and every entry past the first 32, is passed over.
 */
public final class AcceptLanguage {
    private final byte[] header;

    private AcceptLanguage(byte[] header) {
        this.header = header;
    }

    /** What {@code header} asks for. */
    public static AcceptLanguage read(String header) {
        Given.here(header, "header");
        return read(header.getBytes(StandardCharsets.UTF_8));
    }

    /** The same of a header as it arrived. */
    public static AcceptLanguage read(byte[] header) {
        Given.here(header, "header");
        return new AcceptLanguage(header.clone());
    }

    private Frame.Call call(Frame frame, String function) {
        int asked =
                frame.owned(
                        frame.call("lunarlight_accept_language_read").bytes(header),
                        "lunarlight_accept_language_free");
        return frame.call(function).owned(asked);
    }

    private List<Range> ranges(String function) {
        Object read = FullEngine.run(frame -> call(frame, function).read());
        return Json.each(read, range -> Range.parse(Json.text(range)));
    }

    /** What is asked for, the most wanted first. */
    public List<Range> ranges() {
        return ranges("lunarlight_accept_language_ranges");
    }

    /** What is not acceptable, which has a weight of zero. */
    public List<Range> refused() {
        return ranges("lunarlight_accept_language_refused");
    }

    /** The one of {@code available} that is best among those that are not refused, or none. */
    public @Nullable Tag lookup(List<Tag> available) {
        Given.here(available, "available");
        Object at =
                FullEngine.run(
                        frame ->
                                call(frame, "lunarlight_accept_language_lookup")
                                        .json(Tag.texts(available))
                                        .read());
        return at == null ? null : Tag.placed(available, at);
    }
}
