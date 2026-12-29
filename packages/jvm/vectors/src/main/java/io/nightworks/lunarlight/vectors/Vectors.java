package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.secret.Bound;
import io.nightworks.lunarlight.secret.Secret;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.math.BigDecimal;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.function.Function;
import java.util.function.Predicate;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;

/**
 * Reads the vectors of a component and answers every one, so a run names each that was answered
 * otherwise. It names no test framework, so it runs on an Android device as it does under JUnit.
 */
final class Vectors {
    /**
     * What a vector holds where a scanner would take an invented credential for a real one, in the
     * components whose README says so.
     */
    private static final String SEAM = "<>";

    /** The file that marks a directory of vectors the crate alone answers. */
    private static final String CRATE_ONLY = "CRATE-ONLY.md";

    /**
     * The file that marks a directory of vectors the bridge carries no form of, which every
     * package here is a layer over. What a package passes over is marked where the vectors are, so
     * no answer keeps a list of its own.
     */
    private static final String PASSED_OVER = "PASSED-OVER-BY-BRIDGE.md";

    private static final List<String> SEAMED = Arrays.asList("redact", "webhook");

    private final File root;
    private final Predicate<String> asked;

    private String slowest = "";
    private long slowestTook;

    /** The vectors below {@code root}, the repository's {@code vectors/}. */
    Vectors(File root) {
        this(root, name -> true);
    }

    /** Those whose component and name, as {@code hls/read/one}, {@code asked} takes. */
    Vectors(File root, Predicate<String> asked) {
        this.root = root;
        this.asked = asked;
    }

    /** One vector. */
    static final class Case {
        /** Its path below its component, without its extension. */
        final String name;

        final Map<String, @Nullable Object> input;
        final @Nullable Object expect;

        private final File at;

        private Case(File at, String name, Map<String, @Nullable Object> vector) {
            this.at = at;
            this.name = name;
            this.input = Json.object(vector.get("input"));
            this.expect = vector.get("expect");
        }

        /** The part of its name at {@code place}: the first is its kind, but for {@code http}. */
        String part(int place) {
            return name.split("/")[place];
        }

        /** The bytes of the file it names, which is beside it. */
        byte[] file() {
            return bytes(new File(at.getParentFile(), text("file")));
        }

        /** The bytes of the field {@code name}, written as text or in base64. */
        byte[] body(String name) {
            return Vectors.body(input, name);
        }

        String text(String field) {
            return Json.text(input.get(field));
        }
    }

    /**
     * Answers every vector of {@code component} whose name starts with {@code prefix}: how many
     * there were.
     *
     * @throws AssertionError where one is answered otherwise, naming each, or where there is none
     */
    int answer(String component, String prefix, Function<Case, @Nullable Object> answer) {
        List<Case> cases = new ArrayList<>();
        read(new File(root, component), "", SEAMED.contains(component), cases);
        List<String> wrong = new ArrayList<>();
        boolean none = true;
        int ran = 0;
        for (Case one : cases) {
            if (!one.name.startsWith(prefix)) {
                continue;
            }
            none = false;
            if (!asked.test(component + "/" + one.name)) {
                continue;
            }
            ran++;
            String expected = Json.write(sorted(one.expect));
            String answered;
            long from = System.nanoTime();
            try {
                answered = Json.write(sorted(answer.apply(one)));
            } catch (RuntimeException broken) {
                answered = broken.toString();
            }
            long took = System.nanoTime() - from;
            if (took > slowestTook) {
                slowestTook = took;
                slowest = component + "/" + one.name;
            }
            if (!expected.equals(answered)) {
                wrong.add(one.name + "\n  expected " + expected + "\n  answered " + answered);
            }
        }
        if (none) {
            throw new AssertionError("no vector of " + component + " was read");
        }
        if (!wrong.isEmpty()) {
            throw new AssertionError(
                    wrong.size() + " of " + ran + " answered otherwise:\n"
                            + String.join("\n", wrong));
        }
        return ran;
    }

    /** The vector that took longest since this was last asked, and how many milliseconds. */
    String slowest() {
        String said = slowest + " took " + slowestTook / 1_000_000 + " ms";
        slowestTook = 0;
        return said;
    }

    /** What {@code answer} answers as a vector writes it, with a refusal by its kind. */
    static Map<String, @Nullable Object> told(
            Function<LunarlightException, Map<String, @Nullable Object>> refused,
            Supplier<@Nullable Object> answer) {
        try {
            return field("ok", answer.get());
        } catch (LunarlightException refusal) {
            Map<String, @Nullable Object> told = new LinkedHashMap<>(refused.apply(refusal));
            told.put("error", refusal.kind());
            return told;
        }
    }

    /** The same, of a refusal a vector says the kind of alone. */
    static Map<String, @Nullable Object> told(Supplier<@Nullable Object> answer) {
        return told(refusal -> Collections.emptyMap(), answer);
    }

    /** The flag a vector writes, which is not set where it says nothing. */
    static boolean holds(@Nullable Object value) {
        return value != null && Json.flag(value);
    }

    /** The text a vector writes, or none. */
    static @Nullable String textOrNone(@Nullable Object value) {
        return value == null ? null : Json.text(value);
    }

    /** The bytes of the field {@code name} of {@code given}, written as text or in base64. */
    static byte[] body(Map<String, @Nullable Object> given, String name) {
        Object text = given.get(name);
        return text == null
                ? Base64.getDecoder().decode(Json.text(given.get(name + "_base64")))
                : Json.text(text).getBytes(StandardCharsets.UTF_8);
    }

    /** The secret {@code value} bound as a vector writes a binding, or to nothing for none. */
    static Secret bound(String value, @Nullable Object written) {
        if (written == null) {
            return Secret.of(value);
        }
        Map<String, @Nullable Object> given = Json.object(written);
        Bound bound = Bound.to(Json.texts(given.get("hosts")).toArray(new String[0]));
        return Secret.of(value)
                .named(Json.text(given.get("name")))
                .boundTo(holds(given.get("plain")) ? bound.overPlain() : bound);
    }

    static Map<String, @Nullable Object> field(String name, @Nullable Object value) {
        Map<String, @Nullable Object> field = new LinkedHashMap<>();
        field.put(name, value);
        return field;
    }

    /**
     * {@code value} with the members of each object in the order of their names, and each number in
     * one form, as {@code 1e2} is {@code 100.0}.
     */
    static @Nullable Object sorted(@Nullable Object value) {
        if (value instanceof Map) {
            Map<String, @Nullable Object> sorted = new TreeMap<>();
            for (Map.Entry<String, @Nullable Object> member : Json.object(value).entrySet()) {
                sorted.put(member.getKey(), sorted(member.getValue()));
            }
            return sorted;
        }
        if (value instanceof List) {
            List<@Nullable Object> sorted = new ArrayList<>();
            for (Object item : Json.list(value)) {
                sorted.add(sorted(item));
            }
            return sorted;
        }
        if (value instanceof Number) {
            return new BigDecimal(value.toString()).stripTrailingZeros();
        }
        return value;
    }

    private static void read(
            File directory, String below, boolean seams, List<Case> into) {
        File[] files = directory.listFiles();
        if (files == null) {
            throw new AssertionError(directory + " cannot be read");
        }
        Arrays.sort(files);
        for (File file : files) {
            String name = below + file.getName();
            // A name that begins with a full stop is no vector, such as an editor's own file.
            if (file.getName().startsWith(".")
                    || new File(file, CRATE_ONLY).exists()
                    || new File(file, PASSED_OVER).exists()) {
                continue;
            }
            if (file.isDirectory()) {
                read(file, name + "/", seams, into);
            } else if (name.endsWith(".json")) {
                String written = new String(bytes(file), StandardCharsets.UTF_8);
                Object vector = Json.read(seams ? written.replace(SEAM, "") : written);
                into.add(new Case(file, name.substring(0, name.length() - 5), Json.object(vector)));
            }
        }
    }

    private static byte[] bytes(File file) {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (InputStream in = new FileInputStream(file)) {
            byte[] part = new byte[8192];
            for (int count = in.read(part); count >= 0; count = in.read(part)) {
                bytes.write(part, 0, count);
            }
        } catch (IOException refused) {
            throw new AssertionError(file + " cannot be read", refused);
        }
        return bytes.toByteArray();
    }
}
