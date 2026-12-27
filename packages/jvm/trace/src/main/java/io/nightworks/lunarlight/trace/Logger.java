package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.redact.Redactor;
import java.io.IOException;
import java.time.Instant;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Writes the log records of a service, and keeps them until they are sent. It sends nothing by
 * itself: {@link #flush} sends what is held. Any number of threads may use one.
 */
public final class Logger implements AutoCloseable {
    private final Records records;
    private final Options options;

    /**
     * The logger of {@code service}, whose records go to {@code endpoint}, each text of them
     * through {@code redactor}. Both are closed after it.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} as a {@link
     *     Tracer} refuses, and where the options are {@link Options#restarting}
     */
    public Logger(String service, Endpoint endpoint, Redactor redactor, Options options) {
        Given.here(service, "service");
        Given.here(endpoint, "endpoint");
        Given.here(redactor, "redactor");
        Given.here(options, "options");
        this.options = options;
        String described = Json.write(options.described(service));
        records =
                new Records(
                        "logger",
                        FullEngine.keep(
                                frame ->
                                        frame.call("lunarlight_trace_logger_new")
                                                .text(described)
                                                .handle(endpoint.in(frame))
                                                .handle(redactor.kept().in(frame))
                                                .made("lunarlight_trace_logger_free")));
    }

    /**
     * Writes {@code body} now, with {@code attributes} beside it, each text through the redactor.
     *
     * @param context the span it was written in, or none
     */
    public void emit(
            Severity severity,
            String body,
            Attributes attributes,
            @Nullable SpanContext context) {
        Given.here(severity, "severity");
        Given.here(body, "body");
        Given.here(attributes, "attributes");
        Map<String, @Nullable Object> emitted = new LinkedHashMap<>();
        emitted.put("severity", Word.of(severity));
        emitted.put("body", body);
        emitted.put("attributes", attributes.written());
        emitted.put("context", context == null ? null : context.written());
        Instant now = options.clock().instant();
        FullEngine.run(
                frame -> {
                    records.call(frame, "emit").json(emitted).moment(now).done();
                    return null;
                });
    }

    /** What came of every record so far. */
    public Counts counts() {
        return records.counts();
    }

    /** How many records are held. */
    public int pending() {
        return records.pending();
    }

    /** Whether what is held is due to be sent: a whole batch, or a record that waited enough. */
    public boolean due() {
        return records.due(options.clock().instant());
    }

    /** The oldest records that are held, a batch of them, or none. */
    public @Nullable Export take() {
        return records.take();
    }

    /** Counts what the collector answered, as {@link Tracer#settle(Export, Sent)} does. */
    public int settle(Export export, Sent sent) {
        Given.here(export, "export");
        Given.here(sent, "sent");
        return records.settle(export, sent);
    }

    /** Counts that it did not answer, as {@link Tracer#settle(Export, IOException)} does. */
    public void settle(Export export, IOException failure) {
        Given.here(export, "export");
        Given.here(failure, "failure");
        records.settle(export, failure);
    }

    /** Sends what is held now, as {@link Tracer#flush} does: how many the collector took. */
    public int flush(Sender sender) {
        Given.here(sender, "sender");
        return records.flush(options.batch(), sender);
    }

    /** Frees it, with every record it holds that was not sent. */
    @Override
    public void close() {
        records.close();
    }
}
