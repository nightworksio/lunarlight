package io.nightworks.lunarlight.locale;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Word;
import java.nio.charset.StandardCharsets;

/** A language spelled by a system that did not say which it is, and which it is told to be. */
public final class Spelled {
    private final Tag tag;
    private final Spelling spelling;

    private Spelled(Tag tag, Spelling spelling) {
        this.tag = tag;
        this.spelling = spelling;
    }

    /** The language {@code text} spells, and the system told from the marks only it makes. */
    public static Spelled read(String text) {
        Given.here(text, "text");
        return read(text.getBytes(StandardCharsets.UTF_8));
    }

    /** The same of a text as it arrived. */
    public static Spelled read(byte[] text) {
        Given.here(text, "text");
        return FullEngine.run(
                frame -> {
                    String[] system = new String[1];
                    int tag =
                            frame.ownedBeside(
                                    frame.call("lunarlight_locale_read_any_spelled").bytes(text),
                                    "lunarlight_tag_free",
                                    word -> system[0] = word);
                    return new Spelled(
                            Tag.held(frame, tag), Word.read(Spelling.values(), system[0]));
                });
    }

    /** The language. */
    public Tag tag() {
        return tag;
    }

    /** The system. */
    public Spelling spelling() {
        return spelling;
    }
}
