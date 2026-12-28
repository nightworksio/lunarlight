package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Word;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

/**
 * Writes a message as one of a language nobody speaks, so what is not translated, and what does not
 * fit once it is, shows before a translator has seen it.
 */
public final class Pseudo {
    private final Map<String, Object> options;

    private Pseudo(Map<String, Object> options) {
        this.options = options;
        // Options that are refused are refused here, and not at the first message.
        write("", Syntax.MF2);
    }

    /**
     * Options of one's own.
     *
     * @param accents whether letters are accented
     * @param share the share in 100 each text is lengthened by
     * @param open what is written before all a message says
     * @param close what is written after it
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code share_out_of_bounds},
     *     {@code bracket_too_long} or {@code bracket_character}
     */
    public static Pseudo of(boolean accents, int share, String open, String close) {
        Given.here(open, "open");
        Given.here(close, "close");
        Map<String, Object> options = new LinkedHashMap<>();
        options.put("accents", accents);
        options.put("share", share);
        options.put("open", open);
        options.put("close", close);
        return new Pseudo(options);
    }

    /**
     * The options of the preset {@code name}: {@code accented}, {@code bracketed} or {@code
     * expanded}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where it is none
     */
    public static Pseudo preset(String name) {
        Given.here(name, "name");
        return new Pseudo(Collections.singletonMap("preset", name));
    }

    /**
     * The message {@code text}, written so in the same syntax.
     *
     * @throws io.nightworks.lunarlight.LunarlightException as {@link Message#parse} refuses one,
     *     and of kind {@code pseudo_too_long} where it would be longer than one that is read
     */
    public String write(String text, Syntax syntax) {
        Given.here(text, "text");
        Given.here(syntax, "syntax");
        return FullEngine.run(
                frame ->
                        frame.call("lunarlight_messageformat_pseudo")
                                .text(text)
                                .text(Word.of(syntax))
                                .json(options)
                                .answered());
    }

    /**
     * The plain message of Laravel {@code text}, written so: each segment by itself, with its
     * condition, the {@code |} between two and every {@code :name} as they are.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code pseudo_too_long}
     */
    public String laravel(String text) {
        Given.here(text, "text");
        return FullEngine.run(
                frame ->
                        frame.call("lunarlight_messageformat_pseudo_laravel")
                                .text(text)
                                .json(options)
                                .answered());
    }

    /**
     * The text {@code text}, in a syntax of the caller's own, written so around the ranges of it to
     * {@code keep}, in their order: the placeholders the caller found.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code keep_out_of_place} where
     *     a range is out of order, past the end or within a character, and of kind {@code
     *     pseudo_too_long}
     */
    public String keeping(String text, List<Range> keep) {
        Given.here(text, "text");
        Given.here(keep, "keep");
        List<List<Long>> ranges =
                keep.stream()
                        .map(range -> Arrays.asList(range.start(), range.end()))
                        .collect(Collectors.toList());
        return FullEngine.run(
                frame ->
                        frame.call("lunarlight_messageformat_pseudo_keeping")
                                .text(text)
                                .json(ranges)
                                .json(options)
                                .answered());
    }
}
