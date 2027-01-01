package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * A rule by shape: a pattern whose first group is the credential, or the whole match where it has
 * none.
 */
public final class Shape {
    private final String name;
    private final Map<String, Object> written;

    private Shape(String name, Map<String, Object> written) {
        this.name = name;
        this.written = written;
    }

    /**
     * The shape {@code name} of {@code pattern}.
     *
     * @param proofs patterns, each of which has to be found in what it takes out, or that is left
     * @param checksum what is asked of what it finds, or none
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code pattern} where it cannot
     *     be made, with its {@code name} and the {@code reason}
     */
    public static Shape of(
            String name, String pattern, List<String> proofs, @Nullable Checksum checksum) {
        Given.here(name, "name");
        Given.here(pattern, "pattern");
        Given.here(proofs, "proofs");
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("pattern", pattern);
        if (!proofs.isEmpty()) {
            written.put("proof", proofs.size() == 1 ? proofs.get(0) : new ArrayList<>(proofs));
        }
        if (checksum != null) {
            written.put("checksum", Word.of(checksum));
        }
        return checked(name, written);
    }

    /**
     * The segment of a URL's path after {@code prefix}, as a service puts a key there, refused as
     * {@link #of} refuses.
     */
    public static Shape segmentAfter(String name, String prefix) {
        Given.here(name, "name");
        Given.here(prefix, "prefix");
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("after", prefix);
        return checked(name, written);
    }

    private static Shape checked(String name, Map<String, Object> written) {
        written.put("name", name);
        PackageEngine.ENGINE.run(
                frame -> {
                    frame.call("lunarlight_redact_check_shape").json(written).done();
                    return null;
                });
        return new Shape(name, written);
    }

    /** The shapes that ship, in their order, for a list that adds to them or leaves some out. */
    public static List<Shape> standard() {
        List<String> names =
                Json.texts(
                        PackageEngine.ENGINE.run(
                                frame -> frame.call("lunarlight_redact_standard").read()));
        List<Shape> shapes = new ArrayList<>();
        for (String name : names) {
            shapes.add(new Shape(name, Collections.singletonMap("standard", shapes.size())));
        }
        return shapes;
    }

    /** The name a report counts what it takes out by. */
    public String name() {
        return name;
    }

    /** The shape as the rules of another component write it, for the kit's own packages. */
    public Map<String, Object> written() {
        return Collections.unmodifiableMap(written);
    }

    @Override
    public String toString() {
        return "Shape(" + name + ")";
    }
}
