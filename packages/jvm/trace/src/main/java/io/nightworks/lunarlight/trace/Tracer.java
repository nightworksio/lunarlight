package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.redact.Redactor;
import java.io.IOException;
import java.time.Instant;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Begins spans, and keeps those that ended until they are sent. It sends nothing by itself: {@link
 * #flush} sends what is held. Any number of threads may use one.
 */
public final class Tracer implements AutoCloseable {
    /** The random bytes a span takes: 16 for the id of its trace and 8 for its own. */
    private static final int DRAWN = 24;

    private final Records records;
    private final Options options;

    /**
     * The tracer of {@code service}, whose spans go to {@code endpoint}, each text of them through
     * {@code redactor}. Both are closed after it.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where either is
     *     closed, or a limit is none the engine keeps
     */
    public Tracer(String service, Endpoint endpoint, Redactor redactor, Options options) {
        Given.here(service, "service");
        Given.here(endpoint, "endpoint");
        Given.here(redactor, "redactor");
        Given.here(options, "options");
        this.options = options;
        String described = Json.write(options.described(service));
        records =
                new Records(
                        "tracer",
                        PackageEngine.ENGINE.keep(
                                frame ->
                                        frame.call("lunarlight_trace_tracer_new")
                                                .text(described)
                                                .handle(endpoint.in(frame))
                                                .handle(redactor.kept().in(frame))
                                                .made("lunarlight_trace_tracer_free")));
    }

    /** The first span of a trace of its own. */
    public Span begin(String name, SpanKind kind) {
        return begin(name, kind, null);
    }

    /** A span begun now, a child of {@code parent}, or the first of its trace where it is none. */
    public Span begin(String name, SpanKind kind, @Nullable SpanContext parent) {
        Given.here(name, "name");
        Given.here(kind, "kind");
        Map<String, @Nullable Object> begun = new LinkedHashMap<>();
        begun.put("name", name);
        begun.put("kind", Word.of(kind));
        begun.put("parent", parent == null ? null : parent.written());
        byte[] random = new byte[DRAWN];
        options.random().nextBytes(random);
        Instant now = options.clock().instant();
        return PackageEngine.ENGINE.run(
                frame -> {
                    Handle span =
                            records.call(frame, "begin")
                                    .json(begun)
                                    .bytes(random)
                                    .moment(now)
                                    .made("lunarlight_trace_span_free");
                    Object context =
                            frame.call("lunarlight_trace_span_context").handle(span).read();
                    return new Span(span, SpanContext.read(context), now, options.clock());
                });
    }

    /**
     * The context of the trace a request carries on, or none where it carries none or this begins a
     * trace of its own for each request.
     *
     * @param headers as {@link SpanContext#received} takes them
     */
    public @Nullable SpanContext carriedOn(Map<@Nullable String, List<String>> headers) {
        Given.headers(headers, "headers");
        List<Object> written = SpanContext.pairs(headers);
        Object read =
                PackageEngine.ENGINE.run(
                        frame -> records.call(frame, "carried_on").json(written).read());
        return read == null ? null : SpanContext.read(read);
    }

    /** What came of every span so far. */
    public Counts counts() {
        return records.counts();
    }

    /** How many spans ended and are held. */
    public int pending() {
        return records.pending();
    }

    /** Whether what is held is due to be sent: a whole batch, or a span that has waited enough. */
    public boolean due() {
        return records.due(options.clock().instant());
    }

    /** The oldest spans that are held, a batch of them, or none. */
    public @Nullable Export take() {
        return records.take();
    }

    /**
     * Counts what the collector answered of {@code export}: how many spans it took.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code refused} or {@code
     *     failed} where it took none, with how many {@code records} were lost, whether the next
     *     request {@code may_pass}, and the {@code status}
     */
    public int settle(Export export, Sent sent) {
        Given.here(export, "export");
        Given.here(sent, "sent");
        return records.settle(export, sent);
    }

    /**
     * Counts that {@code export} went unanswered, as {@code failure} says.
     *
     * @throws io.nightworks.lunarlight.LunarlightException always, of kind {@code unanswered}, with
     *     {@code failure} as its cause
     */
    public void settle(Export export, IOException failure) {
        Given.here(export, "export");
        Given.here(failure, "failure");
        throw records.lost(export, failure);
    }

    /**
     * Sends what is held now through {@code sender}, a batch at a time: how many spans the
     * collector took. The first batch that fails ends it, and what is held after that one stays.
     *
     * @throws io.nightworks.lunarlight.LunarlightException as either {@code settle} refuses
     */
    public int flush(Sender sender) {
        Given.here(sender, "sender");
        return records.flush(options.batch(), sender);
    }

    /** Frees it, with every span it holds that was not sent. */
    @Override
    public void close() {
        records.close();
    }
}
