package io.nightworks.lunarlight.locale;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** Which of the languages there are fits what is asked for (RFC 4647). */
public final class Locales {
    private Locales() {}

    /** Those of {@code available} that any of {@code ranges} matches, in the ranges' order. */
    public static List<Tag> filter(List<Range> ranges, List<Tag> available) {
        Given.here(ranges, "ranges");
        Given.here(available, "available");
        Object places = chosen("lunarlight_locale_filter", ranges, available);
        return Json.each(places, at -> Tag.placed(available, at));
    }

    /** The one of {@code available} that is best, the first of {@code ranges} first, or none. */
    public static @Nullable Tag lookup(List<Range> ranges, List<Tag> available) {
        Given.here(ranges, "ranges");
        Given.here(available, "available");
        Object at = chosen("lunarlight_locale_lookup", ranges, available);
        return at == null ? null : Tag.placed(available, at);
    }

    private static @Nullable Object chosen(
            String function, List<Range> ranges, List<Tag> available) {
        return FullEngine.run(
                frame ->
                        frame.call(function)
                                .json(Tag.texts(ranges))
                                .json(Tag.texts(available))
                                .read());
    }

    /** What to look for, the most specific first, for someone who asks for {@code tags}. */
    public static List<Tag> fallbacks(List<Tag> tags) {
        Given.here(tags, "tags");
        Object read =
                FullEngine.run(
                        frame ->
                                frame.call("lunarlight_locale_fallbacks")
                                        .json(Tag.texts(tags))
                                        .read());
        return Json.each(read, tag -> Tag.parse(Json.text(tag)));
    }

    /**
     * {@code text}, and what is left of it each time a part is dropped from its end, the longest
     * first. It need not be a tag.
     */
    public static List<String> shortened(String text) {
        Given.here(text, "text");
        return Json.texts(
                FullEngine.run(
                        frame -> frame.call("lunarlight_locale_shortened").text(text).read()));
    }

    /** Whether {@code code} is a code of ISO 639-1, in any case. */
    public static boolean isIso6391(String code) {
        Given.here(code, "code");
        return FullEngine.run(
                frame -> frame.call("lunarlight_locale_is_iso_639_1").text(code).holds());
    }
}
