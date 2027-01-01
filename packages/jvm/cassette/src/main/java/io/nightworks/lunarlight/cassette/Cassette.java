package io.nightworks.lunarlight.cassette;

import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.secret.Lent;
import java.util.Collections;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** Recorded HTTP exchanges, read from a file or handed over by a {@link Recorder}. */
public final class Cassette implements AutoCloseable {
    static final String FREE = "lunarlight_cassette_free";

    private final Kept kept;

    // Kept as it is and not made again: a recording is of an engine that broke off with it.
    Cassette(Handle handle) {
        kept = PackageEngine.ENGINE.held(handle);
    }

    /**
     * The cassette {@code text}, the whole of its file, holds.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code not_json}, {@code
     *     too_long}, {@code version} or {@code invalid}, with the name of the format that was most
     *     likely {@code meant} where one is misspelt
     */
    public static Cassette parse(String text) {
        Given.here(text, "text");
        return read(text, Collections.emptyMap());
    }

    /** The same, of a file of {@code most} bytes at most. */
    public static Cassette parse(String text, int most) {
        Given.here(text, "text");
        return read(text, Collections.singletonMap("bytes", most));
    }

    private static Cassette read(String text, Map<String, Object> limits) {
        return PackageEngine.ENGINE.run(
                frame ->
                        new Cassette(
                                frame.call("lunarlight_cassette_read")
                                        .text(text)
                                        .json(limits)
                                        .made(FREE)));
    }

    Handle in(Frame frame) {
        return kept.in(frame);
    }

    /**
     * What it holds: when it was {@code recorded_at}, and its {@code exchanges}, each a {@code
     * request} of a {@code method}, a {@code url}, {@code headers} and a {@code body}, with a
     * {@code response} of a {@code status}, {@code headers} and a {@code body}, or the {@code
     * failure} it went unanswered by, and its {@code latency_ms}, with why no connection was made,
     * {@code unconnected}, where the file says. A body is a {@code text}, bytes in {@code base64},
     * or why it was {@code omitted}.
     */
    public Map<String, @Nullable Object> exchanges() {
        return Json.object(
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_cassette_exchanges")
                                        .handle(in(frame))
                                        .read()));
    }

    /**
     * The text of its file, as every language writes it.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code invalid} where it holds a
     *     request no client sends
     */
    public String written() {
        return PackageEngine.ENGINE.run(
                frame -> frame.call("lunarlight_cassette_written").handle(in(frame)).answered());
    }

    /**
     * This cassette without what {@code scrub} takes out, for one that was recorded elsewhere.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code leak} where a credential
     *     is still in it, with the {@code places} it is at, and of the rules' own kind where they
     *     make no redactor
     */
    public Cassette scrubbed(Scrub scrub) {
        Given.here(scrub, "scrub");
        Lent lent = new Lent();
        Map<String, Object> written = scrub.written(lent);
        return PackageEngine.ENGINE.run(
                frame ->
                        new Cassette(
                                frame.call("lunarlight_cassette_scrubbed")
                                        .handle(in(frame))
                                        .json(written)
                                        .pointers(lent.handles(frame))
                                        .made(FREE)));
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }
}
