package io.nightworks.lunarlight.cloudevents;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Unshown;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.Collections;
import java.util.Map;

/** What an event carries. Printed, it says its kind and its size and nothing of what it is. */
public final class Data {
    private final Kind kind;
    private final Unshown<byte[]> bytes;

    private Data(Kind kind, byte[] bytes) {
        this.kind = kind;
        this.bytes = new Unshown<>(bytes);
    }

    /** The JSON document {@code text}, which is kept as it is written. */
    public static Data json(String text) {
        Given.here(text, "text");
        return new Data(Kind.JSON, text.getBytes(StandardCharsets.UTF_8));
    }

    /** The text {@code text}. */
    public static Data text(String text) {
        Given.here(text, "text");
        return new Data(Kind.TEXT, text.getBytes(StandardCharsets.UTF_8));
    }

    /** The bytes {@code bytes}. */
    public static Data bytes(byte[] bytes) {
        Given.here(bytes, "bytes");
        return new Data(Kind.BYTES, bytes.clone());
    }

    static Data read(Object written) {
        Answer read = Answer.of(written);
        Data data = read.omissible("json", text -> json(Json.text(text)));
        if (data == null) {
            data = read.omissible("text", text -> text(Json.text(text)));
        }
        return data == null ? new Data(Kind.BYTES, read.read("base64", Json::decoded)) : data;
    }

    Map<String, String> written() {
        switch (kind) {
            case JSON:
                return Collections.singletonMap("json", text());
            case TEXT:
                return Collections.singletonMap("text", text());
            default:
                return Collections.singletonMap(
                        "base64", Base64.getEncoder().encodeToString(bytes.get()));
        }
    }

    /** What it is. */
    public Kind kind() {
        return kind;
    }

    /** Its bytes, a copy: a document's and a text's in UTF-8. */
    public byte[] bytes() {
        return bytes.get().clone();
    }

    /** Its text: a document's as it is written. */
    public String text() {
        return new String(bytes.get(), StandardCharsets.UTF_8);
    }

    @Override
    public String toString() {
        return "Data(" + kind + ", " + bytes.get().length + " bytes)";
    }

    /** What an event's data is. */
    public enum Kind {
        /** A JSON document. */
        JSON,
        /** A text. */
        TEXT,
        /** Bytes that are no text. */
        BYTES
    }
}
