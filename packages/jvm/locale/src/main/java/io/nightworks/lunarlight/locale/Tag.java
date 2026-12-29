package io.nightworks.lunarlight.locale;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * A well-formed language tag, such as {@code nl-BE} or {@code zh-Hant-TW}, in the case RFC 5646
 * writes each part in. It is a value: two are equal where they are written alike.
 *
 * <p>A refusal names the part it is about as {@code subtag}, where it is about one.
 */
public final class Tag {
    private static final String FREE = "lunarlight_tag_free";

    private final String text;

    private Tag(String text) {
        this.text = text;
    }

    /**
     * The tag {@code text} writes.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code too_long}, {@code
     *     malformed} or {@code repeated}
     */
    public static Tag parse(String text) {
        Given.here(text, "text");
        return parse(text.getBytes(StandardCharsets.UTF_8));
    }

    /** The same of a text as it arrived, which is refused as {@code not_utf8} where it is none. */
    public static Tag parse(byte[] text) {
        Given.here(text, "text");
        return PackageEngine.ENGINE.run(
                frame -> made(frame, frame.call("lunarlight_tag_parse").bytes(text)));
    }

    /** The language whose English or own name is {@code name}, whatever its case and accents. */
    public static @Nullable Tag named(String name) {
        Given.here(name, "name");
        return PackageEngine.ENGINE.run(
                frame -> {
                    int found = frame.owned(frame.call("lunarlight_tag_named").text(name), FREE);
                    return found == 0 ? null : held(frame, found);
                });
    }

    /**
     * The language {@code text} spells as {@code spelling} does.
     *
     * @throws io.nightworks.lunarlight.LunarlightException as {@link #parse(String)} refuses a tag
     */
    public static Tag spelled(Spelling spelling, String text) {
        Given.here(text, "text");
        return spelled(spelling, text.getBytes(StandardCharsets.UTF_8));
    }

    /** The same of a text as it arrived. */
    public static Tag spelled(Spelling spelling, byte[] text) {
        Given.here(spelling, "spelling");
        Given.here(text, "text");
        return PackageEngine.ENGINE.run(
                frame ->
                        made(
                                frame,
                                frame.call("lunarlight_locale_read_spelled")
                                        .text(Word.of(spelling))
                                        .bytes(text)));
    }

    /** The tag {@code call} makes. */
    private static Tag made(Frame frame, Frame.Call call) {
        return held(frame, frame.owned(call, FREE));
    }

    private static String text(Frame frame, int tag) {
        return frame.call("lunarlight_tag_text").owned(tag).answered();
    }

    private static Frame.Call parsing(Frame frame, String text) {
        return frame.call("lunarlight_tag_parse").text(text);
    }

    /** A call of {@code function} with this tag, which the engine holds for the operation. */
    Frame.Call call(Frame frame, String function) {
        int tag = frame.owned(parsing(frame, text), FREE);
        return frame.call(function).owned(tag);
    }

    /** {@code call} with this tag after what it is lent already. */
    Frame.Call after(Frame frame, Frame.Call call) {
        return call.owned(frame.owned(parsing(frame, text), FREE));
    }

    /** The tag the engine holds at {@code tag}. */
    static Tag held(Frame frame, int tag) {
        return new Tag(text(frame, tag));
    }

    private Tag derived(String function) {
        return PackageEngine.ENGINE.run(frame -> made(frame, call(frame, function)));
    }

    private @Nullable String called(String function) {
        return PackageEngine.ENGINE.run(frame -> call(frame, function).answeredOrNone());
    }

    /** The one form of the tags that mean the same (RFC 5646, section 4.5). */
    public Tag canonical() {
        return derived("lunarlight_tag_canonical");
    }

    /**
     * With the script and the region it leaves out, as CLDR finds them likely.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code no_likely_subtags} where
     *     CLDR knows nothing of the language
     */
    public Tag maximize() {
        return derived("lunarlight_tag_maximize");
    }

    /** The shortest tag that {@link #maximize} gives the same tag for. */
    public Tag minimize() {
        return derived("lunarlight_tag_minimize");
    }

    /**
     * Asks IANA's registry whether each part of it exists.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code unregistered}, with the
     *     first part that does not
     */
    public void validate() {
        PackageEngine.ENGINE.run(
                frame -> {
                    call(frame, "lunarlight_tag_validate").done();
                    return null;
                });
    }

    /**
     * Its parts: {@code tag}, the whole, and {@code language}, {@code extlang}, {@code script},
     * {@code region}, {@code variants}, {@code extensions} and {@code private_use} where it has
     * them.
     */
    public Map<String, @Nullable Object> parts() {
        return Json.object(PackageEngine.ENGINE.run(
                frame -> call(frame, "lunarlight_tag_parts").read()));
    }

    /** What CLDR calls the language in English, or none. */
    public @Nullable String englishName() {
        return called("lunarlight_tag_english_name");
    }

    /** What CLDR calls the language in that language, or none. */
    public @Nullable String ownName() {
        return called("lunarlight_tag_own_name");
    }

    /** Which way it is written. */
    public Direction direction() {
        return Word.read(
                Direction.values(),
                PackageEngine.ENGINE.run(frame -> call(frame, "lunarlight_tag_direction").word()));
    }

    /**
     * The tag as {@code spelling} spells it.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code unspellable}, with the
     *     part that cannot be said
     */
    public String spelled(Spelling spelling) {
        Given.here(spelling, "spelling");
        return PackageEngine.ENGINE.run(
                frame ->
                        after(
                                        frame,
                                        frame.call("lunarlight_locale_write_spelled")
                                                .text(Word.of(spelling)))
                                .answered());
    }

    /** What is known of how the language addresses its reader, and the words it does so with. */
    public Addressing addressing() {
        return new Addressing(
                Answer.of(
                        PackageEngine.ENGINE.run(
                                frame -> call(frame, "lunarlight_tag_addressing").read())));
    }

    /**
     * The words of {@code text} that address its reader, in their order, or none where nothing is
     * known of the language's. The text is read as it is, so compose it (NFC) first.
     */
    public @Nullable List<Addressing.Mark> addressMarks(String text) {
        Given.here(text, "text");
        Object read =
                PackageEngine.ENGINE.run(
                        frame -> call(frame, "lunarlight_tag_address_marks").text(text).read());
        return Addressing.marks(Answer.of(read), text);
    }

    /** The one of {@code tags} the engine chose, by its place. */
    static Tag placed(List<Tag> tags, @Nullable Object at) {
        int place = Json.count(at);
        if (place < 0 || place >= tags.size()) {
            throw Json.unread();
        }
        return tags.get(place);
    }

    static List<Object> texts(List<?> all) {
        List<Object> texts = new ArrayList<>();
        for (Object one : all) {
            texts.add(one.toString());
        }
        return texts;
    }

    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof Tag && text.equals(((Tag) other).text);
    }

    @Override
    public int hashCode() {
        return text.hashCode();
    }

    /** The tag as it is written. */
    @Override
    public String toString() {
        return text;
    }
}
