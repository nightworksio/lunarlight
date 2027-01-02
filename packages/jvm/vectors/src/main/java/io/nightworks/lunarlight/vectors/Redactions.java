package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.redact.Alike;
import io.nightworks.lunarlight.redact.Checksum;
import io.nightworks.lunarlight.redact.Fresh;
import io.nightworks.lunarlight.redact.Gate;
import io.nightworks.lunarlight.redact.Keys;
import io.nightworks.lunarlight.redact.Learned;
import io.nightworks.lunarlight.redact.Redacted;
import io.nightworks.lunarlight.redact.RedactingStream;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.redact.Shape;
import io.nightworks.lunarlight.redact.Sighting;
import io.nightworks.lunarlight.redact.Spellings;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.OffsetDateTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What {@code redact} answers its vectors, as {@code vectors/redact/README.md} says of them. */
final class Redactions {
    /**
     * In how many places a text is cut for a stream. The engine's own runner cuts at every byte;
     * here it is the crossing of the pieces that is asked.
     */
    private static final int CUTS = 4;

    /** The longest line that can be asked for here, as no array of Java's is longer. */
    private static final long MOST = Integer.MAX_VALUE;

    private Redactions() {}

    static int all(Vectors vectors) {
        return vectors.answer("redact", "", one -> Vectors.told(() -> answer(one)));
    }

    private static @Nullable Object answer(Case one) {
        Map<String, @Nullable Object> given = one.input;
        if (given.containsKey("spell")) {
            Secret secret = Secret.of(one.text("spell"));
            Map<String, @Nullable Object> spelled =
                    Vectors.field("spellings", exposed(Spellings.of(secret)));
            spelled.put("either_case", exposed(Spellings.inEitherCase(secret)));
            return spelled;
        }
        if (given.containsKey("reference")) {
            return Vectors.field("is", Redactor.isReference(one.text("reference")));
        }
        if (given.containsKey("holds")) {
            return Vectors.field("is", keys(given.get("keys")).holds(one.text("holds")));
        }
        if (given.containsKey("gate")) {
            return gated(one);
        }
        if (given.containsKey("alike")) {
            return compared(Json.object(given.get("alike")));
        }
        if (given.containsKey("learned")) {
            return learned(one);
        }
        try (Redactor redactor = new Redactor(rules(given))) {
            return redacted(one, redactor);
        }
    }

    private static List<String> exposed(List<Secret> secrets) {
        List<String> values = new ArrayList<>();
        for (Secret secret : secrets) {
            values.add(secret.exposeText());
        }
        return values;
    }

    private static List<String> texts(Map<String, @Nullable Object> given, String name) {
        Object listed = given.get(name);
        return listed == null ? Collections.emptyList() : Json.texts(listed);
    }

    private static String[] words(Map<String, @Nullable Object> given, String name) {
        return texts(given, name).toArray(new String[0]);
    }

    private static Keys keys(@Nullable Object written) {
        Map<String, @Nullable Object> given = Json.object(written);
        Keys keys = Keys.NONE;
        for (String set : texts(given, "sets")) {
            switch (set) {
                case "credentials":
                    keys = keys.and(Keys.CREDENTIALS);
                    break;
                case "private_content":
                    keys = keys.and(Keys.PRIVATE_CONTENT);
                    break;
                default:
                    keys = keys.and(Keys.SETTINGS);
            }
        }
        return keys.named(words(given, "named"))
                .holding(words(given, "holding"))
                .ending(words(given, "ending"));
    }

    static Shape shape(@Nullable Object written) {
        Map<String, @Nullable Object> given = Json.object(written);
        String name = Json.text(given.get("name"));
        if (given.get("after") != null) {
            return Shape.segmentAfter(name, Json.text(given.get("after")));
        }
        String checksum = Vectors.textOrNone(given.get("checksum"));
        Object proof = given.get("proof");
        List<String> proofs =
                proof instanceof List
                        ? Json.texts(proof)
                        : proof == null
                                ? Collections.emptyList()
                                : Collections.singletonList(Json.text(proof));
        return Shape.of(
                name,
                Json.text(given.get("pattern")),
                proofs,
                checksum == null ? null : Checksum.valueOf(checksum.toUpperCase(Locale.ROOT)));
    }

    /** A secret a vector writes, with its name and when it expires where it says them. */
    private static Secret secret(@Nullable Object written) {
        Map<String, @Nullable Object> given = Json.object(written);
        Secret secret = Secret.of(Json.text(given.get("value")));
        if (given.get("name") != null) {
            secret = secret.withName(Json.text(given.get("name")));
        }
        return given.get("expires") == null
                ? secret
                : secret.withExpires(moment(given.get("expires")));
    }

    private static Instant moment(@Nullable Object written) {
        return OffsetDateTime.parse(Json.text(written)).toInstant();
    }

    private static Rules rules(Map<String, @Nullable Object> input) {
        Object written = input.get("rules");
        Rules rules = Rules.STANDARD;
        if (written == null) {
            return rules;
        }
        Map<String, @Nullable Object> given = Json.object(written);
        if (given.get("marker") != null) {
            rules = rules.marker(Json.text(given.get("marker")));
        }
        if (Vectors.holds(given.get("named_known"))) {
            rules = rules.namingKnown();
        }
        if (given.get("keys") != null) {
            rules = rules.keys(keys(given.get("keys")));
        }
        if (given.get("shapes") != null) {
            rules = rules.shapes(Json.each(given.get("shapes"), Redactions::shape));
        }
        if (given.get("known") != null) {
            for (Object known : Json.list(given.get("known"))) {
                Object text = Json.object(known).get("replacement");
                rules =
                        text == null
                                ? rules.known(secret(known))
                                : rules.knownAs(Json.text(text), secret(known));
            }
        }
        if (given.get("shortest_known") != null) {
            rules = rules.shortestKnown(Json.count(given.get("shortest_known")));
        }
        if (given.get("references") != null) {
            rules = rules.references(keys(given.get("references")));
        }
        for (String handed : texts(given, "handed")) {
            rules = rules.handed(Secret.of(handed));
        }
        return given.get("marker_key") == null
                ? rules
                : rules.markerKey(Secret.of(Json.text(given.get("marker_key"))));
    }

    private static Object gated(Case one) {
        List<Secret> secrets =
                Json.each(one.input.get("gate"), text -> Secret.of(Json.text(text)));
        try (Gate gate = new Gate(secrets)) {
            if (one.input.get("finds") != null) {
                return gate.finds(one.text("finds").getBytes(StandardCharsets.UTF_8));
            }
            if (one.input.get("checked") != null) {
                return Vectors.field("text", gate.check(one.text("checked")).text());
            }
            try (Redactor redactor = new Redactor(rules(one.input))) {
                return Vectors.field(
                        "text", gate.redacted(redactor, one.text("redacted")).text());
            }
        }
    }

    private static Object compared(Map<String, @Nullable Object> given) {
        Fresh fresh = Fresh.STANDARD;
        if (given.get("fresh") != null) {
            Map<String, @Nullable Object> said = Json.object(given.get("fresh"));
            fresh = fresh.uuids(!Boolean.FALSE.equals(said.get("uuids")));
            fresh = fresh.moments(!Boolean.FALSE.equals(said.get("moments")));
            if (said.get("hex") != null) {
                List<Integer> digits = Json.each(said.get("hex"), Json::count);
                fresh = fresh.hex(digits.stream().mapToInt(Integer::intValue).toArray());
            }
        }
        try (Alike alike = new Alike(fresh)) {
            String held = Json.write(given.get("held"));
            return Vectors.field(
                    "difference", alike.difference(held, Json.write(given.get("taken"))));
        }
    }

    /** A clock that tells what a vector says it does. */
    private static final class Set extends Clock {
        private Instant now = Instant.EPOCH;

        @Override
        public ZoneId getZone() {
            return ZoneOffset.UTC;
        }

        @Override
        public Clock withZone(ZoneId zone) {
            return this;
        }

        @Override
        public Instant instant() {
            return now;
        }
    }

    private static Duration seconds(@Nullable Object whole) {
        return Duration.ofSeconds(Json.whole(whole));
    }

    private static Object learned(Case one) {
        Map<String, @Nullable Object> given = Json.object(one.input.get("learned"));
        Learned.Builder builder =
                Learned.of(Json.count(given.get("shortest")), rules(one.input));
        Set clock = new Set();
        // A timed of system leaves the clock the values are made with.
        if (given.get("timed") == null) {
            builder.forGood();
        } else if (!"system".equals(given.get("timed"))) {
            clock.now = moment(given.get("timed"));
            builder.clock(clock);
        }
        if (given.get("many") != null) {
            builder.crowdedPast(Json.count(given.get("many")));
        }
        if (given.get("margin") != null) {
            builder.margin(seconds(given.get("margin")));
        }
        if (given.get("retained") != null) {
            builder.retained(seconds(given.get("retained")));
        }
        if (Vectors.holds(given.get("spelled"))) {
            builder.spelled();
        }
        try (Learned learned = builder.build()) {
            List<@Nullable Object> answers = new ArrayList<>();
            for (Object step : Json.list(one.input.get("steps"))) {
                for (Map.Entry<String, @Nullable Object> what : Json.object(step).entrySet()) {
                    answers.add(stepped(learned, clock, what.getKey(), what.getValue()));
                }
            }
            return answers;
        }
    }

    private static @Nullable Object stepped(
            Learned learned, Set clock, String what, @Nullable Object given) {
        switch (what) {
            case "keep":
                learned.keep(secret(given));
                return null;
            case "keep_until":
                Map<String, @Nullable Object> kept = new LinkedHashMap<>(Json.object(given));
                Instant expires = moment(kept.remove("expires"));
                learned.keepUntil(secret(kept), expires);
                return null;
            case "sent":
                SecretText text = SecretText.of("");
                for (Object item : Json.list(given)) {
                    Map<String, @Nullable Object> piece = Json.object(item);
                    text =
                            piece.get("secret") == null
                                    ? text.and(Json.text(piece.get("plain")))
                                    : text.and(secret(piece.get("secret")));
                }
                learned.sent(text);
                return null;
            case "at":
                if (given != null) {
                    clock.now = moment(given);
                    return null;
                }
                // Past the last instant the engine reads: what reads it is refused.
                clock.now = Instant.MAX;
                try {
                    learned.crowded();
                } catch (LunarlightException refusal) {
                    if (refusal.kind().equals(LunarlightException.REQUEST)) {
                        return null;
                    }
                    throw refusal;
                }
                throw new IllegalStateException("a time past the last there is was told");
            case "crowded":
                return learned.crowded();
            case "many":
                return learned.many();
            case "text":
                try (Redactor redactor = learned.redactor()) {
                    return shown("text", redactor.text(Json.text(given)));
                }
            default:
                throw new IllegalArgumentException(what + " is no step");
        }
    }

    private static Map<String, @Nullable Object> shown(String name, Redacted redacted) {
        Map<String, @Nullable Object> shown =
                Vectors.field(
                        name, name.equals("text") ? redacted.text() : Json.read(redacted.text()));
        shown.put("report", redacted.report());
        return shown;
    }

    private static Object redacted(Case one, Redactor redactor) {
        Map<String, @Nullable Object> given = one.input;
        if (given.containsKey("left_out")) {
            return redactor.leftOut();
        }
        if (given.containsKey("value")) {
            return value(redactor, Json.write(given.get("value")));
        }
        if (given.containsKey("nested")) {
            Map<String, @Nullable Object> nested = Json.object(given.get("nested"));
            Map<String, @Nullable Object> shown = value(redactor, nested(nested));
            shown.put("nested", described(nested, shown.remove("value")));
            return shown;
        }
        if (given.containsKey("repeated")) {
            return repeated(redactor, Json.object(given.get("repeated")));
        }
        if (given.containsKey("text")) {
            return text(redactor, one.text("text"));
        }
        if (given.containsKey("taken")) {
            String text = one.text("taken");
            Map<String, @Nullable Object> shown =
                    Vectors.field("text", redactor.text(text).text());
            shown.put("taken", exposed(redactor.taken(text)));
            return shown;
        }
        if (given.containsKey("scan")) {
            return scanned(redactor.scan(one.text("scan")));
        }
        if (given.containsKey("pieces")) {
            Object longest = given.get("longest_line");
            RedactingStream stream =
                    longest == null
                            ? redactor.stream()
                            : redactor.stream((int) Math.min(Json.whole(longest), MOST));
            List<byte[]> pieces =
                    Json.each(
                            given.get("pieces"),
                            piece -> Json.text(piece).getBytes(StandardCharsets.UTF_8));
            return streamed(stream, pieces);
        }
        List<String> lines = Json.texts(given.get("lines"));
        List<String> changed = new ArrayList<>();
        List<Redacted> all = redactor.texts(lines);
        for (int at = 0; at < lines.size(); at++) {
            if (!all.get(at).text().equals(lines.get(at))) {
                changed.add(lines.get(at));
            }
        }
        return changed;
    }

    private static List<Object> scanned(List<Sighting> found) {
        List<Object> shown = new ArrayList<>();
        for (Sighting one : found) {
            Map<String, @Nullable Object> each = Vectors.field("rule", one.rule());
            each.put("offset", one.offset());
            each.put("line", one.line());
            shown.add(each);
        }
        return shown;
    }

    private static void same(@Nullable Object expected, @Nullable Object other) {
        if (!Json.write(expected).equals(Json.write(other))) {
            throw new IllegalStateException(Json.write(other) + " is not the same");
        }
    }

    /** What is redacted twice is what is redacted once, whole, in a batch and in a stream. */
    private static Object text(Redactor redactor, String text) {
        Redacted once = redactor.text(text);
        Map<String, @Nullable Object> shown = shown("text", once);
        Redacted again = redactor.text(once.text());
        same(once.text(), again.text());
        same(Collections.emptyMap(), again.report());
        same(shown, shown("text", redactor.texts(Collections.singletonList(text)).get(0)));
        byte[] whole = text.getBytes(StandardCharsets.UTF_8);
        // A stream removes a line past its bound, and a text has none.
        int longest = Math.max(whole.length, Redactor.LONGEST_LINE);
        int step = whole.length / CUTS + 1;
        for (int at = 0; at <= whole.length; at += step) {
            same(
                    Vectors.sorted(shown),
                    Vectors.sorted(
                            streamed(
                                    redactor.stream(longest),
                                    Arrays.asList(
                                            Arrays.copyOf(whole, at),
                                            Arrays.copyOfRange(whole, at, whole.length)))));
        }
        return shown;
    }

    private static Map<String, @Nullable Object> streamed(
            RedactingStream stream, List<byte[]> pieces) {
        try (RedactingStream closed = stream) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            for (byte[] piece : pieces) {
                byte[] pushed = closed.push(piece);
                out.write(pushed, 0, pushed.length);
            }
            byte[] rest = closed.finish();
            out.write(rest, 0, rest.length);
            String text = new String(out.toByteArray(), StandardCharsets.UTF_8);
            Map<String, @Nullable Object> shown = Vectors.field("text", text);
            shown.put("report", closed.report());
            return shown;
        }
    }

    /**
     * A list of one value so many times. The answer is held to one of what the value alone is
     * answered as, as text: a million values are more objects than a device has room for.
     */
    private static Object repeated(Redactor redactor, Map<String, @Nullable Object> repeated) {
        int times = Json.count(repeated.get("times"));
        String item = Json.write(repeated.get("value"));
        Redacted all = redactor.json(times(times, item));
        String alone = redactor.json(item).text();
        if (!isTimes(all.text(), times, alone)) {
            throw new IllegalStateException("one of the values is answered otherwise");
        }
        Map<String, @Nullable Object> told = Vectors.field("times", times);
        told.put("value", Json.read(alone));
        Map<String, @Nullable Object> shown = Vectors.field("repeated", told);
        shown.put("report", all.report());
        return shown;
    }

    private static String times(int times, String item) {
        // Its length is known, and a builder that grows holds the text twice.
        StringBuilder all = new StringBuilder(times * (item.length() + 1) + 1);
        for (int at = 0; at < times; at++) {
            all.append(at == 0 ? '[' : ',').append(item);
        }
        return all.append(']').toString();
    }

    /** Whether {@code all} is what {@link #times} makes, which is not made again to tell. */
    private static boolean isTimes(String all, int times, String item) {
        int each = item.length() + 1;
        boolean same = all.length() == times * each + 1 && all.endsWith("]");
        for (int at = 0; same && at < times; at++) {
            same =
                    all.charAt(at * each) == (at == 0 ? '[' : ',')
                            && all.startsWith(item, at * each + 1);
        }
        return same;
    }

    private static Map<String, @Nullable Object> value(Redactor redactor, String json) {
        Redacted once = redactor.json(json);
        Redacted again = redactor.json(once.text());
        same(Json.read(once.text()), Json.read(again.text()));
        same(Collections.emptyMap(), again.report());
        return shown("value", once);
    }

    private static boolean inLists(Map<String, @Nullable Object> described) {
        return Json.text(described.get("within")).equals("list");
    }

    /** The JSON a vector describes as so many lists, or objects of one field, in one another. */
    private static String nested(Map<String, @Nullable Object> described) {
        int levels = Json.count(described.get("levels"));
        boolean lists = inLists(described);
        String nested =
                String.join("", Collections.nCopies(levels, lists ? "[" : "{\"a\":"))
                        + Json.write(described.get("value"))
                        + String.join("", Collections.nCopies(levels, lists ? "]" : "}"));
        Object under = described.get("under");
        return under == null ? nested : "{" + Json.write(under) + ":" + nested + "}";
    }

    /** {@code answer}, described as what was given is. */
    private static Object described(
            Map<String, @Nullable Object> given, @Nullable Object answer) {
        Object under = given.get("under");
        Object value = under == null ? answer : Json.object(answer).get(Json.text(under));
        int levels = 0;
        while (inLists(given) ? value instanceof List : value instanceof Map) {
            if (value instanceof List) {
                List<@Nullable Object> items = Json.list(value);
                if (items.size() != 1) {
                    break;
                }
                value = items.get(0);
            } else {
                Map<String, @Nullable Object> fields = Json.object(value);
                if (fields.size() != 1 || !fields.containsKey("a")) {
                    break;
                }
                value = fields.get("a");
            }
            levels++;
        }
        Map<String, @Nullable Object> told = new LinkedHashMap<>(given);
        told.put("levels", levels);
        told.put("value", value);
        return told;
    }
}
