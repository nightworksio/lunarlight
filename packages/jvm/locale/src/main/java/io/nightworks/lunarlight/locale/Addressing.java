package io.nightworks.lunarlight.locale;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/** What is known of how a language addresses its reader. */
public final class Addressing {
    private final Known known;
    private final @Nullable List<AddressWord> formal;
    private final @Nullable List<AddressWord> informal;

    Addressing(Answer read) {
        known = read.word("addressing", Known.values());
        formal = listed(read, "formal", AddressWord::new);
        informal = listed(read, "informal", AddressWord::new);
    }

    /** A list that is there where the words of the language are known, and nowhere else. */
    private static <T> @Nullable List<T> listed(
            Answer read, String name, Function<Answer, T> made) {
        return read.word("addressing", Known.values()) == Known.WORDS
                ? read.each(name, item -> made.apply(Answer.of(item)))
                : null;
    }

    static @Nullable List<Mark> marks(Answer read, String text) {
        Places places = new Places(text.getBytes(StandardCharsets.UTF_8));
        return listed(read, "marks", mark -> new Mark(mark, places));
    }

    /**
     * The places of a text as Java counts them, where the engine counts bytes of UTF-8. The marks
     * come in the order they stand, so it counts on from the last.
     */
    private static final class Places {
        private final byte[] text;
        private int bytes;
        private int characters;

        private Places(byte[] text) {
            this.text = text;
        }

        private int at(int place) {
            if (place < bytes || place > text.length) {
                throw Json.unread();
            }
            for (; bytes < place; bytes++) {
                characters += units(text[bytes] & 0xff);
            }
            return characters;
        }

        /** The units of UTF-16 the byte {@code lead} starts: two past 16 bits, or none. */
        private static int units(int lead) {
            if (lead >= 0xf0) {
                return 2;
            }
            return lead >= 0xc0 || lead < 0x80 ? 1 : 0;
        }
    }

    /** What is known. */
    public Known known() {
        return known;
    }

    /** The words that address a reader with distance, or none where none are known. */
    public @Nullable List<AddressWord> formal() {
        return formal;
    }

    /** The words that address a reader as a friend, or none where none are known. */
    public @Nullable List<AddressWord> informal() {
        return informal;
    }

    /** What is known of a language. */
    public enum Known {
        /** The words it tells a formal address from an informal one with. */
        WORDS,
        /** That it has one way only, as English has. */
        ONE_WAY,
        /** Nothing. */
        UNKNOWN
    }

    /** Which way a word addresses its reader. */
    public enum Way {
        /** With distance, as German {@code Sie}. */
        FORMAL,
        /** As a friend, as German {@code du}. */
        INFORMAL
    }

    /** A word that addresses a reader one way. */
    public static final class AddressWord {
        private final String word;
        private final boolean exact;
        private final boolean ambiguous;
        private final boolean ambiguousAtStart;

        private AddressWord(Answer read) {
            word = read.text("word");
            exact = read.flag("exact");
            ambiguous = read.flag("ambiguous");
            ambiguousAtStart = read.flag("ambiguous_at_start");
        }

        /** The word, composed (NFC), and in small letters unless it is exact. */
        public String word() {
            return word;
        }

        /** Whether it is found only as it is written, capitals and all. */
        public boolean exact() {
            return exact;
        }

        /** Whether it also means something that addresses nobody this way. */
        public boolean ambiguous() {
            return ambiguous;
        }

        /** Whether it does where a sentence starts, as every word has a capital there. */
        public boolean ambiguousAtStart() {
            return ambiguousAtStart;
        }
    }

    /** A word of a text that addresses its reader, and where it is. */
    public static final class Mark {
        private final Way way;
        private final String word;
        private final boolean ambiguous;
        private final int start;
        private final int end;

        private Mark(Answer read, Places places) {
            way = read.word("address", Way.values());
            word = read.text("word");
            ambiguous = read.flag("ambiguous");
            start = places.at(read.count("start"));
            end = places.at(read.count("end"));
        }

        /** Which way it addresses the reader. */
        public Way way() {
            return way;
        }

        /** The word as the engine holds it, which is {@code du} where the text has {@code Du}. */
        public String word() {
            return word;
        }

        /** Whether it may be something else than a reader addressed this way. */
        public boolean ambiguous() {
            return ambiguous;
        }

        /** Where it starts in the text, as {@link String#substring} counts. */
        public int start() {
            return start;
        }

        /** Where it ends, the first character after it. */
        public int end() {
            return end;
        }
    }
}
