package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.function.Function;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Takes credentials out of texts, values and streams. It is made once and asked of everything; any
 * number of threads may ask one.
 */
public final class Redactor implements AutoCloseable {
    /** How many values one JSON value may hold, itself included. */
    public static final int MOST_VALUES = 1_000_000;

    /** The longest line, in bytes, a stream reads whole unless it is told another. */
    public static final int LONGEST_LINE = 65_536;

    static final String FREE = "lunarlight_redactor_free";

    private final Kept kept;

    /**
     * The redactor of {@code rules}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code marker}, {@code known},
     *     {@code replacement} or {@code marker_key} where the rules make none
     */
    public Redactor(Rules rules) {
        Given.here(rules, "rules");
        Lent lent = new Lent();
        String written = Json.write(rules.written(lent));
        kept =
                PackageEngine.ENGINE.keep(
                        frame ->
                                frame.call("lunarlight_redactor_new")
                                        .text(written)
                                        .pointers(lent.handles(frame))
                                        .made(FREE));
    }

    Redactor(Kept kept) {
        this.kept = kept;
    }

    /** What the engine holds of it, for the kit's own packages. */
    public Kept kept() {
        return kept;
    }

    private Frame.Call call(Frame frame, String function) {
        return frame.call(function).handle(kept.in(frame));
    }

    /** Each of {@code values} as {@code made} holds it, each copy wiped once it is held. */
    static List<Secret> held(List<byte[]> values, Function<byte[], Secret> made) {
        List<Secret> secrets = new ArrayList<>(values.size());
        for (byte[] value : values) {
            secrets.add(made.apply(value));
            Arrays.fill(value, (byte) 0);
        }
        return secrets;
    }

    private @Nullable Object read(String function, String text) {
        return PackageEngine.ENGINE.run(frame -> call(frame, function).text(text).read());
    }

    /**
     * The name of each known value this looks for nowhere, as it is shorter than {@link
     * Rules#shortestKnown} says: none for one without a name, and never a value. Each is shown
     * wherever it is written, so a caller that finds any here warns of it, or refuses to go on.
     */
    public List<@Nullable String> leftOut() {
        return Json.each(
                PackageEngine.ENGINE.run(
                        frame -> call(frame, "lunarlight_redactor_left_out").read()),
                name -> name == null ? null : Json.text(name));
    }

    /** {@code text} without what the rules match. */
    public Redacted text(String text) {
        Given.here(text, "text");
        return Redacted.read(read("lunarlight_redactor_text", text));
    }

    /** Each of {@code texts} as {@link #text} answers it, asked of the engine once. */
    public List<Redacted> texts(List<String> texts) {
        Given.here(texts, "texts");
        List<Redacted> redacted =
                Json.each(read("lunarlight_redactor_texts", Json.write(texts)), Redacted::read);
        // Paired by their places, one text less would show what another held.
        if (redacted.size() != texts.size()) {
            throw Json.unread();
        }
        return redacted;
    }

    /** What {@link #text} takes out of {@code text}, in the order it stands. */
    public List<Secret> taken(String text) {
        Given.here(text, "text");
        return PackageEngine.ENGINE.run(
                frame -> {
                    Handle list =
                            call(frame, "lunarlight_redactor_taken")
                                    .text(text)
                                    .made("lunarlight_secret_list_free");
                    try {
                        return held(Lent.values(frame, list), Secret::of);
                    } finally {
                        list.close();
                    }
                });
    }

    /**
     * Every secret in {@code text}, told without a part of it, so a check that refuses a recording
     * says what leaked to whoever reads it.
     */
    public List<Sighting> scan(String text) {
        Given.here(text, "text");
        return Json.each(
                read("lunarlight_redactor_scan", text), found -> new Sighting(Answer.of(found)));
    }

    /**
     * The value {@code json} writes without what the rules match, written as JSON.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code too_many} where it holds
     *     more than {@link #MOST_VALUES} values
     */
    public Redacted json(String json) {
        Given.here(json, "json");
        Map<String, String> answer =
                Json.members(
                        PackageEngine.ENGINE.run(
                                frame ->
                                        call(frame, "lunarlight_redactor_value")
                                                .text(json)
                                                .answered()),
                        "value",
                        "report");
        return new Redacted(
                String.valueOf(answer.get("value")),
                Redacted.report(Json.read(String.valueOf(answer.get("report")))));
    }

    /** A stream, which answers as {@link #text} does wherever its input is cut. */
    public RedactingStream stream() {
        return stream(LONGEST_LINE);
    }

    /** A stream that reads lines of up to {@code longestLine} bytes whole. */
    public RedactingStream stream(int longestLine) {
        return new RedactingStream(
                PackageEngine.ENGINE.run(
                        frame ->
                                call(frame, "lunarlight_redactor_stream")
                                        .limit(longestLine)
                                        .made("lunarlight_stream_free")));
    }

    /**
     * Whether {@code name} is plainly the name of a secret and no secret, as {@code SERVER_TOKEN}
     * is, which {@link Rules#references} leaves: words of capitals, each with digits after it or
     * none, or of digits alone, joined by {@code _} and beginning with a capital, a word at most
     * 15 long and the name at most 64.
     */
    public static boolean isReference(String name) {
        Given.here(name, "name");
        return PackageEngine.ENGINE.run(
                frame -> frame.call("lunarlight_redact_is_reference").text(name).holds());
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }
}
