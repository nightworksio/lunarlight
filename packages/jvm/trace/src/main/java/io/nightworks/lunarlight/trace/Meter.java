package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Moments;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.redact.Redactor;
import java.io.IOException;
import java.time.Instant;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import org.jspecify.annotations.Nullable;

/** Counts and measures the work of a service. Any number of threads may use one. */
public final class Meter implements AutoCloseable {
    /** What a point is counted under once a metric holds as many sets of attributes as it may. */
    public static final String OVERFLOW = "otel.metric.overflow";

    private final Records records;
    private final Options options;

    // The time it was last asked: a meter that is made again after a fault counts from there.
    private volatile Instant last;

    /**
     * The meter of {@code service}, started now, each text through {@code redactor}, which is
     * closed after it.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} as a {@link
     *     Tracer} refuses, and where the options are {@link Options#restarting}
     */
    public Meter(String service, Redactor redactor, Temporality temporality, Options options) {
        Given.here(service, "service");
        Given.here(redactor, "redactor");
        Given.here(temporality, "temporality");
        Given.here(options, "options");
        this.options = options;
        Map<String, Object> written = options.described(service);
        written.put("temporality", Word.of(temporality));
        String described = Json.write(written);
        last = options.clock().instant();
        records =
                new Records(
                        "meter",
                        PackageEngine.ENGINE.keep(
                                frame ->
                                        frame.call("lunarlight_trace_meter_new")
                                                .text(described)
                                                .handle(redactor.kept().in(frame))
                                                .moment(last)
                                                .made("lunarlight_trace_meter_free")));
    }

    private Instant now() {
        // One the engine does not hold is refused here, so that none is kept to start again at.
        Instant now = Instant.ofEpochMilli(Moments.asked(options.clock().instant()));
        last = now;
        return now;
    }

    /**
     * The counter {@code name}, which only ever grows: the same one each time it is asked for.
     *
     * @param unit such as {@code s} or {@code By}, or empty
     */
    public Counter counter(String name, String description, String unit) {
        Given.here(name, "name");
        Given.here(description, "description");
        Given.here(unit, "unit");
        return new Counter(
                name,
                PackageEngine.ENGINE.keep(
                        frame ->
                                records.call(frame, "counter")
                                        .text(name)
                                        .text(description)
                                        .text(unit)
                                        .made("lunarlight_trace_counter_free")));
    }

    /** The histogram {@code name} with {@link Histogram#defaultBounds}, for milliseconds. */
    public Histogram histogram(String name, String description, String unit) {
        return histogram(name, description, unit, Histogram.defaultBounds());
    }

    /**
     * The histogram {@code name}: the same one each time it is asked for, with the bounds it was
     * first given.
     *
     * @param bounds the most each bucket holds. One that is no number or infinite is passed over
     */
    public Histogram histogram(String name, String description, String unit, double[] bounds) {
        Given.here(name, "name");
        Given.here(description, "description");
        Given.here(unit, "unit");
        Given.here(bounds, "bounds");
        List<Double> finite =
                Arrays.stream(bounds)
                        .filter(Double::isFinite)
                        .boxed()
                        .collect(Collectors.toList());
        return new Histogram(
                name,
                PackageEngine.ENGINE.keep(
                        frame ->
                                records.call(frame, "histogram")
                                        .text(name)
                                        .text(description)
                                        .text(unit)
                                        .json(finite)
                                        .made("lunarlight_trace_histogram_free")));
    }

    /** Every metric as it stands now, to be sent to {@code endpoint}, or none without a point. */
    public @Nullable Export take(Endpoint endpoint) {
        Given.here(endpoint, "endpoint");
        Instant now = now();
        return records.take((frame, call) -> call.handle(endpoint.in(frame)).moment(now));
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
        throw records.lost(export, failure);
    }

    /** Sends every metric to {@code endpoint}, as {@link Tracer#flush} does. */
    public int flush(Endpoint endpoint, Sender sender) {
        Given.here(endpoint, "endpoint");
        Given.here(sender, "sender");
        return records.flush(1, () -> take(endpoint), sender);
    }

    /** What came of every point so far. */
    public Counts counts() {
        return records.counts();
    }

    /** Every metric as the text Prometheus reads, counted from when this started. */
    public String prometheus() {
        Instant now = now();
        return PackageEngine.ENGINE.run(
                frame -> records.call(frame, "prometheus").moment(now).answered());
    }

    /** Frees it, with what it counted. */
    @Override
    public void close() {
        records.close();
    }
}
