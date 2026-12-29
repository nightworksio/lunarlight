package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What the {@code Plural-Forms} of a gettext catalogue says: which form a count takes. */
public final class PluralForms implements AutoCloseable {
    private static final String FREE = "lunarlight_plural_forms_free";

    private final Kept kept;
    private final String written;

    private PluralForms(String value) {
        kept =
                PackageEngine.ENGINE.keep(
                        frame ->
                                frame.call("lunarlight_plural_forms_parse").text(value).made(FREE));
        written =
                PackageEngine.ENGINE.run(
                        frame -> call(frame, "lunarlight_plural_forms_written").answered());
    }

    /**
     * The field whose value is {@code value}, {@code nplurals=N; plural=EXPR;}.
     *
     * @throws LunarlightException where it cannot be read, of the kind of the problem {@link
     *     Problem#of} has
     */
    public static PluralForms parse(String value) {
        Given.here(value, "value");
        return new PluralForms(value);
    }

    /**
     * The field of a catalogue's header, or none where it has none, refused as {@link #parse}
     * refuses, and where it is there twice.
     */
    public static @Nullable PluralForms fromHeader(String header) {
        Given.here(header, "header");
        String value =
                PackageEngine.ENGINE.run(
                        frame -> {
                            Handle found =
                                    frame.call("lunarlight_plural_forms_from_header")
                                            .text(header)
                                            .madeOrNone(FREE);
                            if (found == null) {
                                return null;
                            }
                            try {
                                return frame.call("lunarlight_plural_forms_written")
                                        .handle(found)
                                        .answered();
                            } finally {
                                found.close();
                            }
                        });
        return value == null ? null : new PluralForms(value);
    }

    private Frame.Call call(Frame frame, String function) {
        return frame.call(function).handle(kept.in(frame));
    }

    /** How many forms the language has. */
    public int count() {
        return PackageEngine.ENGINE.run(
                frame -> call(frame, "lunarlight_plural_forms_nplurals").counted());
    }

    /**
     * The value of the expression for {@code count}, a whole number of 64 bits as a catalogue
     * writes it.
     *
     * @return the digits, which may be past what a {@code long} holds
     * @throws LunarlightException of kind {@code division_by_zero} or {@code too_deep} where it has
     *     no value, and of kind {@code not_a_count} where the count is none
     */
    public String evaluate(String count) {
        Given.here(count, "count");
        return PackageEngine.ENGINE.run(
                frame -> call(frame, "lunarlight_plural_forms_evaluate").text(count).answered());
    }

    /**
     * The form gettext takes for {@code count}: the value of the expression, or the first form
     * where it has none or there is no such form.
     *
     * @throws LunarlightException of kind {@code not_a_count} where it is none
     */
    public int form(String count) {
        Given.here(count, "count");
        return PackageEngine.ENGINE.run(
                frame -> call(frame, "lunarlight_plural_forms_form").text(count).counted());
    }

    /** The same of a count that is not below nothing. */
    public int form(long count) {
        return form(Long.toString(count));
    }

    /**
     * How the forms go with the categories CLDR has for {@code locale}: {@code forms}, the
     * categories of each; {@code names}, the one that names each, or null; {@code findings}, where
     * the two disagree; and {@code agrees}, whether they do.
     *
     * @throws LunarlightException of kind {@code request} where it is no language tag
     */
    public Map<String, @Nullable Object> categories(String locale) {
        Given.here(locale, "locale");
        return Json.object(
                PackageEngine.ENGINE.run(
                        frame ->
                                call(frame, "lunarlight_plural_forms_categories")
                                        .text(locale)
                                        .read()));
    }

    /** The field as it is written back, with the parentheses C needs and no others. */
    @Override
    public String toString() {
        return written;
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }
}
