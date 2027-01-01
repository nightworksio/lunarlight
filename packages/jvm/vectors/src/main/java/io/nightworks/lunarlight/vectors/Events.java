package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.cloudevents.Data;
import io.nightworks.lunarlight.cloudevents.Event;
import io.nightworks.lunarlight.cloudevents.Judged;
import io.nightworks.lunarlight.cloudevents.Limits;
import io.nightworks.lunarlight.cloudevents.Message;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/** What {@code cloudevents} answers its vectors. */
final class Events {
    private Events() {}

    static int all(Vectors vectors) {
        return vectors.answer(
                "cloudevents", "", one -> Vectors.told(Events::about, () -> answer(one)));
    }

    /** The attribute and the event of a batch a refusal is about, where it says one. */
    private static Map<String, @Nullable Object> about(LunarlightException refusal) {
        Map<String, @Nullable Object> about = new LinkedHashMap<>();
        for (String name : Arrays.asList("attribute", "event")) {
            Object said = refusal.detail().get(name);
            if (said != null) {
                about.put(name, said);
            }
        }
        return about;
    }

    private static @Nullable Object answer(Case one) {
        switch (one.part(0) + "/" + one.part(1)) {
            case "json/read":
                return shown(Message.readEvent(one.body("document"), limits(one)));
            case "json/batch":
                return shown(Message.readBatch(one.body("document"), limits(one)));
            case "json/each":
                return judged(Message.readEachOfBatch(one.body("document"), limits(one)));
            case "json/write":
                return Message.structured(event(Json.object(one.input.get("event")))).text();
            case "http/read":
                return read(one);
            case "http/write":
                return written(one);
            default:
                throw new IllegalArgumentException("no such kind of case");
        }
    }

    private static Limits limits(Case one) {
        Limits limits = Limits.DEFAULT;
        Object given = one.input.get("limits");
        if (given != null) {
            for (Map.Entry<String, @Nullable Object> limit : Json.object(given).entrySet()) {
                int most = Json.count(limit.getValue());
                switch (limit.getKey()) {
                    case "bytes":
                        limits = limits.bytes(most);
                        break;
                    case "depth":
                        limits = limits.depth(most);
                        break;
                    case "extensions":
                        limits = limits.extensions(most);
                        break;
                    default:
                        limits = limits.events(most);
                }
            }
        }
        return limits;
    }

    private static Event event(Map<String, @Nullable Object> given) {
        Event.Builder event =
                Event.of(
                        Json.text(given.get("id")),
                        Json.text(given.get("source")),
                        Json.text(given.get("type")));
        if (given.get("datacontenttype") != null) {
            event.contentType(Json.text(given.get("datacontenttype")));
        }
        if (given.get("dataschema") != null) {
            event.schema(Json.text(given.get("dataschema")));
        }
        if (given.get("subject") != null) {
            event.subject(Json.text(given.get("subject")));
        }
        if (given.get("time") != null) {
            event.time(Json.text(given.get("time")));
        }
        if (given.get("extensions") != null) {
            Json.object(given.get("extensions"))
                    .forEach((name, value) -> extend(event, name, value));
        }
        if (given.get("data") != null) {
            event.data(data(Json.object(given.get("data"))));
        }
        return event.build();
    }

    private static void extend(Event.Builder event, String name, @Nullable Object value) {
        if (value instanceof Boolean) {
            event.extension(name, (Boolean) value);
        } else if (value instanceof Long) {
            event.extension(name, Json.count(value));
        } else {
            event.extension(name, Json.text(value));
        }
    }

    private static Data data(Map<String, @Nullable Object> given) {
        if (given.get("json") != null) {
            return Data.json(Json.text(given.get("json")));
        }
        if (given.get("text") != null) {
            return Data.text(Json.text(given.get("text")));
        }
        return Data.bytes(Base64.getDecoder().decode(Json.text(given.get("base64"))));
    }

    private static List<Object> judged(List<Judged> events) {
        List<Object> all = new ArrayList<>();
        for (Judged one : events) {
            Event event = one.event();
            LunarlightException refusal = one.refusal();
            if (event != null) {
                all.add(Vectors.field("ok", shown(event)));
            } else if (refusal != null) {
                Map<String, @Nullable Object> told = Vectors.field("error", refusal.kind());
                told.putAll(about(refusal));
                all.add(told);
            }
        }
        return all;
    }

    private static List<Object> shown(List<Event> events) {
        List<Object> all = new ArrayList<>();
        for (Event event : events) {
            all.add(shown(event));
        }
        return all;
    }

    private static Object shown(Event event) {
        Map<String, @Nullable Object> shown = Vectors.field("id", event.id());
        shown.put("source", event.source());
        shown.put("type", event.type());
        shown.put("datacontenttype", event.contentType());
        shown.put("dataschema", event.schema());
        shown.put("subject", event.subject());
        shown.put("time", event.time());
        shown.put("extensions", event.extensions().isEmpty() ? null : event.extensions());
        Data data = event.data();
        if (data != null) {
            shown.put(
                    "data",
                    data.kind() == Data.Kind.BYTES
                            ? Vectors.field(
                                    "base64", Base64.getEncoder().encodeToString(data.bytes()))
                            : Vectors.field(Word.of(data.kind()), data.text()));
        }
        // A vector leaves out what an event does not say.
        shown.values().removeIf(Objects::isNull);
        return shown;
    }

    private static Object read(Case one) {
        Map<@Nullable String, List<String>> headers = new LinkedHashMap<>();
        for (Object item : Json.list(one.input.get("headers"))) {
            List<@Nullable Object> pair = Json.list(item);
            headers.computeIfAbsent(Json.text(pair.get(0)), name -> new ArrayList<>())
                    .add(Json.text(pair.get(1)));
        }
        Message.Received received = Message.read(headers, one.body("body"), limits(one));
        Map<String, @Nullable Object> shown = Vectors.field("mode", Word.of(received.mode()));
        shown.put("events", shown(received.events()));
        return shown;
    }

    private static Object written(Case one) {
        List<Event> events =
                Json.each(one.input.get("events"), event -> event(Json.object(event)));
        Message message;
        switch (one.text("mode")) {
            case "binary":
                message = Message.binary(events.get(0));
                break;
            case "structured":
                message = Message.structured(events.get(0));
                break;
            default:
                message = Message.batched(events);
        }
        List<Object> headers = new ArrayList<>();
        message.headers().forEach((name, value) -> headers.add(Arrays.asList(name, value)));
        Map<String, @Nullable Object> shown = Vectors.field("headers", headers);
        byte[] body = message.body();
        if (Arrays.equals(message.text().getBytes(StandardCharsets.UTF_8), body)) {
            shown.put("body", message.text());
        } else {
            shown.put("body_base64", Base64.getEncoder().encodeToString(body));
        }
        return shown;
    }
}
