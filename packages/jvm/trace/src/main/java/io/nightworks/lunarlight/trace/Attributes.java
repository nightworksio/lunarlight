package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Given;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * What is said of a span, a point or a record, each under a key. Every text passes through the
 * redactor before it is kept. Each setter answers a copy.
 */
public final class Attributes {
    private static final String VALUES = "values";

    /** None yet. */
    public static final Attributes NONE = new Attributes(Collections.emptyList());

    private final List<Map<String, Object>> written;

    private Attributes(List<Map<String, Object>> written) {
        this.written = written;
    }

    private Attributes said(String key, String kind, Object value) {
        Map<String, Object> attribute = new LinkedHashMap<>();
        attribute.put("key", key);
        attribute.put(kind, value);
        List<Map<String, Object>> more = new ArrayList<>(written);
        more.add(attribute);
        return new Attributes(more);
    }

    /** With a text. */
    public Attributes with(String key, String value) {
        Given.here(key, "key");
        Given.here(value, "value");
        return said(key, "text", value);
    }

    /** With a whole number. */
    public Attributes with(String key, long value) {
        Given.here(key, "key");
        return said(key, "int", value);
    }

    /** With a flag. */
    public Attributes with(String key, boolean value) {
        Given.here(key, "key");
        return said(key, "bool", value);
    }

    /** With a number that may have a fraction, and may be none or infinite. */
    public Attributes with(String key, double value) {
        Given.here(key, "key");
        return said(key, "double", fraction(value));
    }

    /** With a list of texts. */
    public Attributes withTexts(String key, Collection<String> values) {
        Given.here(key, "key");
        Given.here(values, VALUES);
        return said(key, "texts", new ArrayList<>(values));
    }

    /** With a list of whole numbers. */
    public Attributes withWholes(String key, long... values) {
        Given.here(key, "key");
        Given.here(values, VALUES);
        List<Object> each = new ArrayList<>();
        for (long value : values) {
            each.add(value);
        }
        return said(key, "ints", each);
    }

    /** With a list of flags. */
    public Attributes withFlags(String key, boolean... values) {
        Given.here(key, "key");
        Given.here(values, VALUES);
        List<Object> each = new ArrayList<>();
        for (boolean value : values) {
            each.add(value);
        }
        return said(key, "bools", each);
    }

    /** With a list of numbers that may have a fraction. */
    public Attributes withFractions(String key, double... values) {
        Given.here(key, "key");
        Given.here(values, VALUES);
        List<Object> each = new ArrayList<>();
        for (double value : values) {
            each.add(fraction(value));
        }
        return said(key, "doubles", each);
    }

    // JSON has no number for these, so the engine reads each by its name, which is Java's too.
    private static Object fraction(double value) {
        if (Double.isFinite(value)) {
            return value;
        }
        return Double.toString(value);
    }

    List<Map<String, Object>> written() {
        return written;
    }

    /** The keys: a value may hold what the redactor takes out. */
    @Override
    public String toString() {
        List<Object> keys = new ArrayList<>();
        for (Map<String, Object> attribute : written) {
            keys.add(attribute.get("key"));
        }
        return keys.toString();
    }
}
