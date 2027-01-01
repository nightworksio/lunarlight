package io.nightworks.lunarlight.cloudevents;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Unshown;
import io.nightworks.lunarlight.internal.Word;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.stream.Collectors;
import org.jspecify.annotations.Nullable;

/** What an HTTP request or answer carries events as: its headers and its body. */
public final class Message {
    private static final String LIMITS = "limits";

    /** The media type of one event. */
    public static final String EVENT_JSON = "application/cloudevents+json";

    /** The media type of a batch. */
    public static final String BATCH_JSON = "application/cloudevents-batch+json";

    private static final String CONTENT_TYPE = "content-type";

    private final Map<String, String> headers;
    private final Unshown<byte[]> body;

    private Message(Map<String, String> headers, byte[] body) {
        this.headers = headers;
        this.body = new Unshown<>(body);
    }

    /** The message that carries {@code event}, its data as the body. */
    public static Message binary(Event event) {
        Given.here(event, "event");
        return of(Mode.BINARY, Collections.singletonList(event));
    }

    /** The message that carries {@code event} as a JSON document. */
    public static Message structured(Event event) {
        Given.here(event, "event");
        return of(Mode.STRUCTURED, Collections.singletonList(event));
    }

    /** The message that carries {@code events} as a JSON list. */
    public static Message batched(List<Event> events) {
        Given.here(events, "events");
        return of(Mode.BATCHED, events);
    }

    private static Message of(Mode mode, List<Event> events) {
        List<Object> written = events.stream().map(Event::parts).collect(Collectors.toList());
        Object read =
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_cloudevents_message")
                                        .text(Word.of(mode))
                                        .json(written)
                                        .read());
        Answer said = Answer.of(read);
        Map<String, String> headers = new LinkedHashMap<>();
        for (List<String> header : said.each("headers", Json::pair)) {
            headers.put(header.get(0), header.get(1));
        }
        byte[] body = said.read("body", Json::decoded);
        return new Message(Collections.unmodifiableMap(headers), body);
    }

    /**
     * The events of the message of {@code headers}, as {@code HttpHeaders.map()} and {@code
     * HttpURLConnection.getHeaderFields()} hand them out, and {@code body}. The headers that say
     * nothing of an event, a credential's among them, are not handed to the engine.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where it carries none, of a kind such as
     *     {@code mode} or {@code missing}, with the {@code attribute} it is about and which {@code
     *     event} of a batch
     */
    public static Received read(
            Map<@Nullable String, List<String>> headers, byte[] body, Limits limits) {
        Given.headers(headers, "headers");
        Given.here(body, "body");
        Given.here(limits, LIMITS);
        List<Object> own = own(headers);
        Object read =
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_cloudevents_received")
                                        .json(own)
                                        .bytes(body)
                                        .json(limits.written())
                                        .read());
        Answer said = Answer.of(read);
        return new Received(said.word("mode", Mode.values()), said.read("events", Event::read));
    }

    /** The headers that say something of an event, each a name and a value. */
    private static List<Object> own(Map<@Nullable String, List<String>> headers) {
        List<Object> own = new ArrayList<>();
        for (Map.Entry<@Nullable String, List<String>> header : headers.entrySet()) {
            String name = header.getKey();
            // HttpURLConnection has the status line under no name.
            String lower = name == null ? "" : name.toLowerCase(Locale.ROOT);
            if (lower.equals(CONTENT_TYPE) || lower.startsWith("ce-")) {
                for (String value : header.getValue()) {
                    own.add(Arrays.asList(name, value));
                }
            }
        }
        return own;
    }

    private static List<Event> document(String media, byte[] document, Limits limits) {
        return read(
                        Collections.singletonMap(CONTENT_TYPE, Collections.singletonList(media)),
                        document,
                        limits)
                .events();
    }

    /** The event a JSON document is, refused as {@link #read} refuses a message. */
    public static Event readEvent(byte[] document, Limits limits) {
        Given.here(document, "document");
        Given.here(limits, LIMITS);
        return Json.sized(document(EVENT_JSON, document, limits), 1).get(0);
    }

    /** The events a JSON list is, refused as {@link #read} refuses a message. */
    public static List<Event> readBatch(byte[] document, Limits limits) {
        Given.here(document, "document");
        Given.here(limits, LIMITS);
        return document(BATCH_JSON, document, limits);
    }

    /**
     * What is answered for each event of a JSON list of them, in their order, so that one that is
     * none costs no other.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where there is no batch to read events
     *     from, as the document is too large, no JSON around its events or no list, or has more
     *     events than the limits allow
     */
    public static List<Judged> readEachOfBatch(byte[] document, Limits limits) {
        Given.here(document, "document");
        Given.here(limits, LIMITS);
        Object read =
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_cloudevents_each")
                                        .bytes(document)
                                        .json(limits.written())
                                        .read());
        return Answer.of(read).read("events", Judged::read);
    }

    /** Each header, by its name in lower case. */
    public Map<String, String> headers() {
        return headers;
    }

    /** The body, a copy. */
    public byte[] body() {
        return body.get().clone();
    }

    /** The body as text, which a structured and a batched one are. */
    public String text() {
        return new String(body.get(), StandardCharsets.UTF_8);
    }

    /** The names of its headers and the size of its body, and nothing of what they hold. */
    @Override
    public String toString() {
        return "Message(" + headers.keySet() + ", " + body.get().length + " bytes)";
    }

    /** What a message carried. */
    public static final class Received {
        private final Mode mode;
        private final List<Event> events;

        private Received(Mode mode, List<Event> events) {
            this.mode = mode;
            this.events = events;
        }

        /** How it carried them. */
        public Mode mode() {
            return mode;
        }

        /** The events, in their order. */
        public List<Event> events() {
            return events;
        }

        @Override
        public String toString() {
            return mode + " " + events;
        }
    }
}
