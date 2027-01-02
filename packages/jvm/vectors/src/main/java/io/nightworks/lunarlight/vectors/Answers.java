package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.hls.Address;
import io.nightworks.lunarlight.hls.AttributeValue;
import io.nightworks.lunarlight.hls.EveryAddress;
import io.nightworks.lunarlight.hls.Playlist;
import io.nightworks.lunarlight.hls.ReadOptions;
import io.nightworks.lunarlight.hls.Skipped;
import io.nightworks.lunarlight.hls.Tag;
import io.nightworks.lunarlight.http.ByteRange;
import io.nightworks.lunarlight.http.ContentRange;
import io.nightworks.lunarlight.http.RangeAnswer;
import io.nightworks.lunarlight.http.Ranges;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.schedule.Cron;
import io.nightworks.lunarlight.schedule.Interval;
import io.nightworks.lunarlight.schedule.Stretch;
import io.nightworks.lunarlight.schedule.Week;
import io.nightworks.lunarlight.schedule.Zone;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.time.Instant;
import java.time.LocalDateTime;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/** What each component answers its vectors, as each component's README says of them. */
final class Answers {
    private Answers() {}

    static int hls(Vectors vectors) {
        return vectors.answer("hls", "", Answers::hls);
    }

    /** The byte ranges alone, which are what the package has of {@code http}. */
    static int http(Vectors vectors) {
        return vectors.answer("http", "range/", Answers::http);
    }

    static int schedule(Vectors vectors) {
        return vectors.answer("schedule", "", Answers::schedule);
    }

    private static @Nullable Object hls(Case one) {
        switch (one.part(0)) {
            case "read":
                return Vectors.told(() -> shown(playlist(one)));
            case "rewrite":
                return Vectors.told(() -> rewritten(one));
            case "every":
                return Vectors.told(() -> every(one));
            case "value":
                return Vectors.field("ok", shown(AttributeValue.read(one.text("value"))));
            default:
                throw new IllegalArgumentException("no such kind of case");
        }
    }

    private static Playlist playlist(Case one) {
        return Playlist.read(bytes(one), options(one));
    }

    private static byte[] bytes(Case one) {
        Object text = one.input.get("playlist");
        return text == null
                ? Base64.getDecoder().decode(one.text("playlist_base64"))
                : Json.text(text).getBytes(StandardCharsets.UTF_8);
    }

    private static Map<String, @Nullable Object> every(Case one) {
        EveryAddress every = EveryAddress.read(bytes(one), options(one));
        Map<String, @Nullable Object> shown =
                Vectors.field("addresses", addresses(every.addresses()));
        shown.put("written", every.rewrite(replacing(one)));
        return shown;
    }

    private static ReadOptions options(Case one) {
        ReadOptions options = ReadOptions.NONE;
        Object address = one.input.get("address");
        if (address != null) {
            // Lent whole, as one that is signed is.
            options = options.address(SecretText.of(Secret.of(Json.text(address))));
        }
        Object imported = one.input.get("imported");
        if (imported != null) {
            Map<String, String> variables = new LinkedHashMap<>();
            for (Object item : Json.list(imported)) {
                List<@Nullable Object> pair = Json.list(item);
                variables.put(Json.text(pair.get(0)), Json.text(pair.get(1)));
            }
            options = options.imported(variables);
        }
        Object limits = one.input.get("limits");
        if (limits != null) {
            Map<String, @Nullable Object> given = Json.object(limits);
            if (given.containsKey("bytes")) {
                options = options.mostBytes(whole(given, "bytes"));
            }
            if (given.containsKey("lines")) {
                options = options.mostLines(whole(given, "lines"));
            }
            if (given.containsKey("expanded")) {
                options = options.mostExpanded(whole(given, "expanded"));
            }
        }
        return options;
    }

    private static int whole(Map<String, @Nullable Object> given, String name) {
        return Math.toIntExact(Json.whole(given.get(name)));
    }

    private static String rewritten(Case one) {
        return playlist(one).rewrite(replacing(one));
    }

    private static Function<Address, @Nullable SecretText> replacing(Case one) {
        Map<String, @Nullable Object> replace = Json.object(one.input.get("replace"));
        return address -> {
            Object with = replace.get(address.reference());
            return with == null ? null : SecretText.of(Json.text(with));
        };
    }

    private static List<Object> addresses(List<Address> all) {
        List<Object> addresses = new ArrayList<>();
        for (Address address : all) {
            Map<String, @Nullable Object> shown = Vectors.field("line", address.line());
            shown.put("role", word(address.role()));
            shown.put("tag", address.tag());
            shown.put("attribute", address.attribute());
            shown.put("written", address.written());
            shown.put("reference", address.reference());
            shown.put("resolved", address.resolved());
            addresses.add(shown);
        }
        return addresses;
    }

    private static Map<String, @Nullable Object> shown(Playlist playlist) {
        List<Object> tags = new ArrayList<>();
        for (Tag tag : playlist.tags()) {
            Map<String, @Nullable Object> shown = Vectors.field("line", tag.line());
            shown.put("name", tag.name());
            shown.put("value", tag.value());
            shown.put("attributes", pairs(tag.attributes()));
            tags.add(shown);
        }
        List<Object> skipped = new ArrayList<>();
        for (Skipped line : playlist.skipped()) {
            Map<String, @Nullable Object> shown = Vectors.field("line", line.line());
            shown.put("reason", line.reason());
            skipped.add(shown);
        }
        Map<String, @Nullable Object> shown = Vectors.field("kind", word(playlist.kind()));
        shown.put("version", playlist.version());
        shown.put("tags", tags);
        shown.put("addresses", addresses(playlist.addresses()));
        shown.put("skipped", skipped);
        shown.put("variables", pairs(playlist.variables()));
        return shown;
    }

    private static @Nullable Object shown(@Nullable AttributeValue value) {
        if (value == null) {
            return null;
        }
        Map<String, @Nullable Object> shown = Vectors.field("quoted", value.quoted());
        shown.put("list", value.list());
        shown.put("enumerated", value.enumerated());
        shown.put("integer", digits(value.integer()));
        shown.put("hex", value.hex());
        shown.put("hex_bytes", hex(value.hexBytes()));
        // A number read keeps the digits it was written with, but for the text a vector has of one.
        shown.put("float", value.floating() == null ? null : value.enumerated());
        shown.put("signed_float", value.signedFloating() == null ? null : value.enumerated());
        List<BigInteger> sides = value.resolution();
        shown.put(
                "resolution",
                sides == null ? null : Arrays.asList(digits(sides.get(0)), digits(sides.get(1))));
        return shown;
    }

    private static @Nullable String digits(@Nullable Object number) {
        return number == null ? null : number.toString();
    }

    private static @Nullable String hex(byte @Nullable [] bytes) {
        if (bytes == null) {
            return null;
        }
        StringBuilder digits = new StringBuilder();
        for (byte one : bytes) {
            digits.append(Character.forDigit(one >> 4 & 15, 16));
            digits.append(Character.forDigit(one & 15, 16));
        }
        return digits.toString();
    }

    private static List<Object> pairs(Map<String, String> named) {
        List<Object> pairs = new ArrayList<>();
        for (Map.Entry<String, String> one : named.entrySet()) {
            pairs.add(Arrays.asList(one.getKey(), one.getValue()));
        }
        return pairs;
    }

    private static String word(Enum<?> constant) {
        return constant.name().toLowerCase(Locale.ROOT);
    }

    private static @Nullable Object http(Case one) {
        switch (one.part(1)) {
            case "read":
                return Vectors.told(Answers::at, () -> read(one.text("field")));
            case "content":
                return Vectors.told(
                        Answers::at, () -> shown(Ranges.readContentRange(one.text("field"))));
            case "answer":
                return Vectors.field("ok", answered(one));
            case "received":
                return Vectors.told(() -> received(one));
            default:
                throw new IllegalArgumentException("no such kind of case");
        }
    }

    private static Map<String, @Nullable Object> at(LunarlightException refusal) {
        return Vectors.field("at", refusal.number("at"));
    }

    private static Object read(String field) {
        List<Object> shown = new ArrayList<>();
        List<ByteRange> ranges = Ranges.read(field);
        for (ByteRange range : ranges) {
            Map<String, @Nullable Object> one = Vectors.field("first", position(range.first()));
            one.put("last", position(range.last()));
            one.put("suffix", position(range.suffixLength()));
            shown.add(one);
        }
        Map<String, @Nullable Object> read = Vectors.field("ranges", shown);
        // A suffix of no bytes is read, as a server may be sent one, and never written.
        read.put(
                "written",
                field.equals("bytes=-0") ? field : Ranges.write(ranges.toArray(new ByteRange[0])));
        return read;
    }

    private static Map<String, @Nullable Object> shown(ContentRange range) {
        Map<String, @Nullable Object> shown = Vectors.field("first", position(range.first()));
        shown.put("last", position(range.last()));
        shown.put("complete", position(range.complete()));
        shown.put("written", range.toString());
        return shown;
    }

    private static @Nullable String position(@Nullable Long position) {
        return position == null ? null : Long.toUnsignedString(position);
    }

    /**
     * The one header of a case the call reads, or none. Two of one name are handed over as HTTP
     * joins them, which is what a client's or a server's own API answers for a name.
     */
    private static @Nullable String header(Case one, String name) {
        List<String> values = new ArrayList<>();
        for (Object item : Json.list(one.input.get("headers"))) {
            List<@Nullable Object> header = Json.list(item);
            if (Json.text(header.get(0)).equalsIgnoreCase(name)) {
                values.add(Json.text(header.get(1)));
            }
        }
        return values.isEmpty() ? null : String.join(", ", values);
    }

    private static Object answered(Case one) {
        long length = Long.parseUnsignedLong(one.text("length"));
        RangeAnswer answer = Ranges.answer(one.text("method"), header(one, "range"), length);
        Map<String, @Nullable Object> shown = Vectors.field("status", answer.status());
        shown.put("content_range", answer.contentRange());
        ByteRange part = answer.part();
        if (part == null || part.first() == null || part.last() == null) {
            shown.put("part", null);
        } else {
            Map<String, @Nullable Object> sent = Vectors.field("first", position(part.first()));
            sent.put("last", position(part.last()));
            sent.put("length", position(part.last() - part.first() + 1));
            shown.put("part", sent);
        }
        return shown;
    }

    private static Object received(Case one) {
        Object asked = one.input.get("asked");
        int status = whole(one.input, "status");
        ContentRange range =
                Ranges.received(
                        asked == null ? null : "bytes=" + asked,
                        status,
                        header(one, "content-range"));
        return range == null ? "whole" : shown(range);
    }

    private static @Nullable Object schedule(Case one) {
        if (one.part(0).equals("cron")) {
            return Vectors.told(Answers::field, () -> shown(Cron.read(one.text("text"))));
        }
        if (one.part(0).equals("interval")) {
            return Vectors.told(Answers::field, () -> interval(one));
        }
        try (Zone zone = Zone.of(ZoneId.of(one.text("zone")))) {
            switch (one.part(0)) {
                case "fires":
                    int count = whole(one.input, "count");
                    Instant after = Instant.parse(one.text("after"));
                    return Vectors.told(
                            Answers::field,
                            () -> texts(zone.fires(one.text("cron"), after, count)));
                case "quiet":
                    return Vectors.told(
                            Answers::field,
                            () -> stretches(zone.quiet(one.text("window"), instants(one))));
                case "weekly":
                    return Vectors.told(Answers::field, () -> week(one, zone));
                case "instant":
                    Zone.Gap gap = Zone.Gap.valueOf(one.text("gap").toUpperCase(Locale.ROOT));
                    Instant at = zone.instant(LocalDateTime.parse(one.text("wall")), gap);
                    return Vectors.field("ok", text(at));
                default:
                    throw new IllegalArgumentException("no such kind of case");
            }
        }
    }

    /** What an interval fires at, of which the first is its next. */
    private static Object interval(Case one) {
        Interval every = Interval.ofMinutes(whole(one.input, "minutes"));
        Instant after = Instant.parse(one.text("after"));
        List<Instant> fires = every.fires(after, whole(one.input, "count"));
        Instant next = every.next(after);
        if (!fires.isEmpty() && !fires.get(0).equals(next)) {
            throw new IllegalStateException("the next is " + next);
        }
        return texts(fires);
    }

    private static Map<String, @Nullable Object> field(LunarlightException refusal) {
        String field = refusal.text("field");
        return field == null ? new LinkedHashMap<>() : Vectors.field("field", field);
    }

    private static Object shown(Cron cron) {
        Map<String, @Nullable Object> shown = Vectors.field("either_day", cron.eitherDay());
        for (Cron.Field field : Cron.Field.values()) {
            shown.put(word(field), new ArrayList<Object>(cron.values(field)));
        }
        return shown;
    }

    private static Object week(Case one, Zone zone) {
        Week week = zone.weekly(one.text("window"), instants(one));
        Map<String, @Nullable Object> shown = Vectors.field("written", week.toString());
        shown.put("stretches", stretches(week.stretches()));
        return shown;
    }

    private static List<Instant> instants(Case one) {
        List<Instant> instants = new ArrayList<>();
        for (Object at : Json.list(one.input.get("at"))) {
            instants.add(Instant.parse(Json.text(at)));
        }
        return instants;
    }

    private static List<Object> texts(Collection<Instant> instants) {
        List<Object> texts = new ArrayList<>();
        for (Instant at : instants) {
            texts.add(text(at));
        }
        return texts;
    }

    private static List<Object> stretches(List<Stretch> stretches) {
        List<Object> shown = new ArrayList<>();
        for (Stretch stretch : stretches) {
            Map<String, @Nullable Object> one = Vectors.field("holds", stretch.holds());
            one.put("start", text(stretch.start()));
            one.put("end", text(stretch.end()));
            shown.add(one);
        }
        return shown;
    }

    /** {@code at} as a vector writes one: a year before the common era has six digits there. */
    private static @Nullable String text(@Nullable Instant at) {
        String text = at == null ? null : at.toString();
        return text != null && text.startsWith("-") ? "-00" + text.substring(1) : text;
    }
}
