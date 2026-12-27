package io.nightworks.lunarlight.statement;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * What a file is read with: the year it is read in, for a format that writes a date without one,
 * the limits that are not the reader's own, and the format where it is not to be detected.
 */
public final class Options {
    private final String written;

    private Options(String written) {
        this.written = written;
        FullEngine.run(
                frame -> {
                    frame.call("lunarlight_statement_check_options").text(written).done();
                    return null;
                });
    }

    /**
     * The options of {@code year}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where no reader
     *     reads in that year
     */
    public static Options of(int year) {
        return new Options(Json.write(Collections.singletonMap("year", year)));
    }

    /**
     * The options a configuration writes as JSON, {@code { "year", "limits", "format" }}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where it names a
     *     year, a limit or a format there is not
     */
    public static Options read(String json) {
        Given.here(json, "json");
        return new Options(json);
    }

    private Options with(String name, Object value) {
        Map<String, Object> changed = new LinkedHashMap<>();
        Json.object(Json.read(written))
                .forEach(
                        (key, held) -> {
                            if (held != null) {
                                changed.put(key, held);
                            }
                        });
        changed.put(name, value);
        return new Options(Json.write(changed));
    }

    /** The same, read as the format {@code format}. */
    public Options format(String format) {
        Given.here(format, "format");
        return with("format", format);
    }

    /**
     * The same within {@code limits}, by their names: {@code bytes}, {@code line}, {@code lines},
     * {@code field}, {@code entries} and {@code depth}.
     */
    public Options limits(Map<String, Long> limits) {
        Given.here(limits, "limits");
        return with("limits", limits);
    }

    /** The options as JSON. */
    @Override
    public String toString() {
        return written;
    }
}
