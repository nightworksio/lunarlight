package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.locale.AcceptLanguage;
import io.nightworks.lunarlight.locale.Addressing;
import io.nightworks.lunarlight.locale.Locales;
import io.nightworks.lunarlight.locale.Range;
import io.nightworks.lunarlight.locale.Spelled;
import io.nightworks.lunarlight.locale.Spelling;
import io.nightworks.lunarlight.locale.Tag;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;

/** What {@code locale} answers its vectors: each asks one thing of each of a list of texts. */
final class Languages {
    private static final Set<String> BESIDE =
            new HashSet<>(Arrays.asList("available", "base64", "language", "spelling"));

    private Languages() {}

    static int all(Vectors vectors) {
        return vectors.answer("locale", "", Languages::answer);
    }

    private static Object answer(Case one) {
        List<String> asked = new ArrayList<>(one.input.keySet());
        asked.removeAll(BESIDE);
        if (asked.size() != 1) {
            throw new IllegalArgumentException(asked + " asks other than one thing");
        }
        boolean encoded = Vectors.holds(one.input.get("base64"));
        Map<String, @Nullable Object> answers = new LinkedHashMap<>();
        for (String text : Json.texts(one.input.get(asked.get(0)))) {
            byte[] bytes =
                    encoded
                            ? Base64.getDecoder().decode(text)
                            : text.getBytes(StandardCharsets.UTF_8);
            answers.put(text, orRefused(() -> answer(one, asked.get(0), text, bytes)));
        }
        return Vectors.field("ok", answers);
    }

    /** What is answered, or the kind it is refused with. */
    private static @Nullable Object orRefused(Supplier<@Nullable Object> answer) {
        try {
            return answer.get();
        } catch (LunarlightException refusal) {
            if (refusal.kind().equals(LunarlightException.FAULT)) {
                throw refusal;
            }
            return Vectors.field("error", refusal.kind());
        }
    }

    private static @Nullable Object answer(Case one, String asked, String text, byte[] bytes) {
        switch (asked) {
            case "parse":
                return Tag.parse(bytes).parts();
            case "canonical":
                return Tag.parse(text).canonical().toString();
            case "validate":
                Tag.parse(text).validate();
                return true;
            case "fallbacks":
                return texts(Locales.fallbacks(tags(listed(text))));
            case "filter":
                return texts(Locales.filter(ranges(text), available(one)));
            case "lookup":
                return textOrNone(Locales.lookup(ranges(text), available(one)));
            case "accept":
                return accepted(AcceptLanguage.read(bytes), available(one));
            case "read":
                return written(Tag.spelled(spelling(one), bytes), spelling(one));
            case "write":
                return writtenAndReadBack(Tag.parse(text), spelling(one));
            case "spelled":
                Spelled spelled = Spelled.read(bytes);
                Map<String, @Nullable Object> shown = written(spelled.tag(), spelled.spelling());
                shown.put("spelling", Word.of(spelled.spelling()));
                return shown;
            case "likely":
                Tag tag = Tag.parse(text);
                Map<String, @Nullable Object> likely =
                        Vectors.field("maximize", orRefused(() -> tag.maximize().toString()));
                likely.put("minimize", orRefused(() -> tag.minimize().toString()));
                return likely;
            case "shortened":
                return Locales.shortened(text);
            case "names":
                Map<String, @Nullable Object> names =
                        Vectors.field("english", Tag.parse(text).englishName());
                names.put("own", Tag.parse(text).ownName());
                return names;
            case "named":
                return textOrNone(Tag.named(text));
            case "direction":
                return Word.of(Tag.parse(text).direction());
            case "iso_639_1":
                return Locales.isIso6391(text);
            case "address_words":
                return shown(Tag.parse(text).addressing());
            case "address_marks":
                return marked(Tag.parse(one.text("language")), text);
            default:
                throw new IllegalArgumentException(asked + " is nothing to ask");
        }
    }

    private static List<String> listed(String text) {
        return Arrays.asList(text.split(", ", -1));
    }

    private static List<Tag> tags(List<String> texts) {
        List<Tag> tags = new ArrayList<>();
        for (String text : texts) {
            tags.add(Tag.parse(text));
        }
        return tags;
    }

    private static List<Tag> available(Case one) {
        return tags(Json.texts(one.input.get("available")));
    }

    private static List<Range> ranges(String text) {
        List<Range> ranges = new ArrayList<>();
        for (String one : listed(text)) {
            ranges.add(Range.parse(one));
        }
        return ranges;
    }

    private static List<Object> texts(List<?> all) {
        List<Object> texts = new ArrayList<>();
        for (Object one : all) {
            texts.add(one.toString());
        }
        return texts;
    }

    private static @Nullable String textOrNone(@Nullable Tag tag) {
        return tag == null ? null : tag.toString();
    }

    private static Spelling spelling(Case one) {
        return Spelling.valueOf(one.text("spelling").toUpperCase(Locale.ROOT));
    }

    private static Object accepted(AcceptLanguage asked, List<Tag> available) {
        Map<String, @Nullable Object> shown = Vectors.field("ranges", texts(asked.ranges()));
        shown.put("refused", texts(asked.refused()));
        shown.put("lookup", textOrNone(asked.lookup(available)));
        return shown;
    }

    private static Map<String, @Nullable Object> written(Tag tag, Spelling spelling) {
        Map<String, @Nullable Object> shown = Vectors.field("tag", tag.toString());
        shown.put("written", tag.spelled(spelling));
        return shown;
    }

    private static String writtenAndReadBack(Tag tag, Spelling spelling) {
        String written = tag.spelled(spelling);
        Tag back = Tag.spelled(spelling, written);
        if (!back.equals(tag)) {
            throw new IllegalStateException(written + " is read back as " + back);
        }
        return written;
    }

    private static Object shown(Addressing addressing) {
        Map<String, @Nullable Object> shown =
                Vectors.field("addressing", Word.of(addressing.known()));
        if (addressing.formal() != null) {
            shown.put("formal", words(addressing.formal()));
        }
        if (addressing.informal() != null) {
            shown.put("informal", words(addressing.informal()));
        }
        return shown;
    }

    private static List<Object> words(@Nullable List<Addressing.AddressWord> words) {
        List<Object> all = new ArrayList<>();
        for (Addressing.AddressWord word :
                words == null ? Collections.<Addressing.AddressWord>emptyList() : words) {
            Map<String, @Nullable Object> shown = Vectors.field("word", word.word());
            shown.put("exact", word.exact());
            shown.put("ambiguous", word.ambiguous());
            shown.put("ambiguous_at_start", word.ambiguousAtStart());
            all.add(shown);
        }
        return all;
    }

    private static Object marked(Tag language, String text) {
        Map<String, @Nullable Object> shown =
                Vectors.field("addressing", Word.of(language.addressing().known()));
        List<Addressing.Mark> marks = language.addressMarks(text);
        if (marks != null) {
            List<Object> all = new ArrayList<>();
            for (Addressing.Mark mark : marks) {
                Map<String, @Nullable Object> one = Vectors.field("address", Word.of(mark.way()));
                one.put("word", mark.word());
                one.put("ambiguous", mark.ambiguous());
                // A vector counts bytes of UTF-8, and Java the characters of its own.
                one.put("start", bytes(text, mark.start()));
                one.put("end", bytes(text, mark.end()));
                all.add(one);
            }
            shown.put("marks", all);
        }
        return shown;
    }

    private static int bytes(String text, int characters) {
        return text.substring(0, characters).getBytes(StandardCharsets.UTF_8).length;
    }
}
