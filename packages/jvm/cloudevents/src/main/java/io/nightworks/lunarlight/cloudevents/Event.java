package io.nightworks.lunarlight.cloudevents;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Unshown;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import org.jspecify.annotations.Nullable;

/**
 * An event, each attribute of which is held to its rule. Printed, it says which event it is and
 * nothing of its data, or of what an extension holds.
 */
public final class Event {
    private static final String SOURCE = "source";
    private static final String SUBJECT = "subject";

    private final Unshown<Answer> parts;
    private final @Nullable Data data;

    private Event(Answer parts) {
        this.parts = new Unshown<>(parts);
        // Read here, so an event that is not one is refused before anything is asked of it.
        parts.text("id");
        parts.text(SOURCE);
        parts.text("type");
        data = parts.omissible("data", Data::read);
    }

    /** An event {@code id} of {@code source}, of the type {@code type}, to say more of. */
    public static Builder of(String id, String source, String type) {
        Given.here(id, "id");
        Given.here(source, SOURCE);
        Given.here(type, "type");
        return new Builder(id, source, type);
    }

    static List<Event> read(@Nullable Object events) {
        return Json.each(events, Event::one);
    }

    static Event one(@Nullable Object event) {
        return new Event(Answer.of(event));
    }

    Map<String, @Nullable Object> parts() {
        return parts.get().members();
    }

    /** Which event it is, of its source. */
    public String id() {
        return parts.get().text("id");
    }

    /** Where it happened, a URI reference. */
    public String source() {
        return parts.get().text(SOURCE);
    }

    /** What happened. */
    public String type() {
        return parts.get().text("type");
    }

    /** The media type of its data, or none. */
    public @Nullable String contentType() {
        return parts.get().omissible("datacontenttype", Json::text);
    }

    /** The URI of its data's schema, or none. */
    public @Nullable String schema() {
        return parts.get().omissible("dataschema", Json::text);
    }

    /** What it is about, of its source, or none. */
    public @Nullable String subject() {
        return parts.get().omissible(SUBJECT, Json::text);
    }

    /** When it happened, in RFC 3339 as it was written, or none. */
    public @Nullable String time() {
        return parts.get().omissible("time", Json::text);
    }

    /** Its extensions by name, each a {@code String}, a {@code Boolean} or a {@code Long}. */
    public Map<String, @Nullable Object> extensions() {
        Map<String, @Nullable Object> held = parts.get().omissible("extensions", Json::object);
        return held == null ? Collections.emptyMap() : held;
    }

    /** What it carries, or none. */
    public @Nullable Data data() {
        return data;
    }

    @Override
    public String toString() {
        return "Event("
                + id()
                + ", "
                + type()
                + ", extensions "
                + new TreeSet<>(extensions().keySet())
                + ", "
                + data()
                + ")";
    }

    /** What is said of an event before it is one. */
    public static final class Builder {
        private final Map<String, Object> parts = new LinkedHashMap<>();
        private final Map<String, Object> extensions = new LinkedHashMap<>();

        private Builder(String id, String source, String type) {
            parts.put("id", id);
            parts.put(SOURCE, source);
            parts.put("type", type);
        }

        /** The media type of its data. */
        public Builder contentType(String media) {
            Given.here(media, "media");
            parts.put("datacontenttype", media);
            return this;
        }

        /** The URI of its data's schema. */
        public Builder schema(String uri) {
            Given.here(uri, "uri");
            parts.put("dataschema", uri);
            return this;
        }

        /** What it is about. */
        public Builder subject(String subject) {
            Given.here(subject, SUBJECT);
            parts.put(SUBJECT, subject);
            return this;
        }

        /** When it happened, in RFC 3339, as an {@code Instant} writes itself. */
        public Builder time(String moment) {
            Given.here(moment, "moment");
            parts.put("time", moment);
            return this;
        }

        /** An extension that is a text. */
        public Builder extension(String name, String value) {
            Given.here(name, "name");
            Given.here(value, "value");
            extensions.put(name, value);
            return this;
        }

        /** An extension that is a flag. */
        public Builder extension(String name, boolean value) {
            Given.here(name, "name");
            extensions.put(name, value);
            return this;
        }

        /** An extension that is a whole number. */
        public Builder extension(String name, int value) {
            Given.here(name, "name");
            extensions.put(name, value);
            return this;
        }

        /** What it carries. */
        public Builder data(Data data) {
            Given.here(data, "data");
            parts.put("data", data.written());
            return this;
        }

        /**
         * The event.
         *
         * @throws io.nightworks.lunarlight.LunarlightException where an attribute breaks its rule,
         *     of a kind such as {@code uri}, with the {@code attribute} it is about
         */
        public Event build() {
            Map<String, Object> written = new LinkedHashMap<>(parts);
            if (!extensions.isEmpty()) {
                written.put("extensions", extensions);
            }
            Object checked =
                    PackageEngine.ENGINE.run(
                            frame ->
                                    frame.call("lunarlight_cloudevents_checked")
                                            .json(written)
                                            .read());
            return new Event(Answer.of(checked));
        }
    }
}
