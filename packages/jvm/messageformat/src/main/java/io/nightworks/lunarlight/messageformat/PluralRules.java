package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** The plural rules of a locale. */
public final class PluralRules implements AutoCloseable {
    private final Kept kept;

    private PluralRules(String function, String locale) {
        kept =
                PackageEngine.ENGINE.keep(
                        frame ->
                                frame.call(function)
                                        .text(locale)
                                        .made("lunarlight_plural_rules_free"));
    }

    /**
     * Those by which {@code locale} counts, as in <em>1 file</em>.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where it is no
     *     language tag
     */
    public static PluralRules cardinal(String locale) {
        Given.here(locale, "locale");
        return new PluralRules("lunarlight_plural_rules_cardinal", locale);
    }

    /** Those by which it orders, as in <em>1st</em>, refused as {@link #cardinal} refuses. */
    public static PluralRules ordinal(String locale) {
        Given.here(locale, "locale");
        return new PluralRules("lunarlight_plural_rules_ordinal", locale);
    }

    private Frame.Call call(Frame frame, String function) {
        return frame.call(function).handle(kept.in(frame));
    }

    /**
     * The category of {@code number}, such as {@code one} or {@code other}. It is a text, since
     * {@code 1.0} is not {@code 1} to every language.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code not_a_number}
     */
    public String category(String number) {
        Given.here(number, "number");
        return PackageEngine.ENGINE.run(
                frame -> call(frame, "lunarlight_plural_rules_category").text(number).word());
    }

    /** Its categories, each with the rule that chooses it as CLDR writes it. */
    public Map<String, String> categories() {
        Map<String, String> categories = new LinkedHashMap<>();
        Json.object(
                        PackageEngine.ENGINE.run(
                                frame ->
                                        call(frame, "lunarlight_plural_rules_categories").read()))
                .forEach((name, rule) -> categories.put(name, Json.text(rule)));
        return Collections.unmodifiableMap(categories);
    }

    /**
     * CLDR's samples of the numbers each category is for: {@code integers} and {@code decimals},
     * and {@code more_integers} and {@code more_decimals}, whether its list goes on past them.
     */
    public Map<String, @Nullable Object> samples() {
        return Json.object(
                PackageEngine.ENGINE.run(
                        frame -> call(frame, "lunarlight_plural_rules_samples").read()));
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }
}
