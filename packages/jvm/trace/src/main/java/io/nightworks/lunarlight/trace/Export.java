package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.AbstractMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** Records that were taken to be sent, and the request that sends them. */
public final class Export {
    private final Signal signal;
    private final int records;
    private final String host;
    private final String method;
    private final SecretText url;
    private final List<Map.Entry<String, SecretText>> headers;
    private final byte[] body;
    private final @Nullable Integer most;

    private Export(Frame frame, Handle held) {
        signal = Word.read(Signal.values(), call(frame, held, "signal").word());
        records = call(frame, held, "records").counted();
        host = call(frame, held, "host").answered();
        byte[] sent = call(frame, held, "body").answeredBytes();
        if (sent == null) {
            throw Json.unread();
        }
        body = sent;
        Lent lent = new Lent();
        int secrets = call(frame, held, "secrets").counted();
        for (int place = 0; place < secrets; place++) {
            lent.place(secret(frame, held, place));
        }
        Answer request = Answer.of(call(frame, held, "request").read());
        method = request.text("method");
        url = request.read("url", lent::text);
        headers = request.each("headers", header -> header(header, lent));
        most = request.orNone("most", Json::count);
    }

    /** What {@code held} exports, which is freed: nothing of it is left in the engine. */
    static Export of(Frame frame, Handle held) {
        try {
            return new Export(frame, held);
        } finally {
            held.close();
        }
    }

    private static Frame.Call call(Frame frame, Handle held, String what) {
        return frame.call("lunarlight_trace_export_" + what).handle(held);
    }

    private static Secret secret(Frame frame, Handle held, int place) {
        Handle handle = call(frame, held, "secret").number(place).made("lunarlight_secret_free");
        try {
            return Lent.back(frame, handle);
        } finally {
            handle.close();
        }
    }

    private static Map.Entry<String, SecretText> header(@Nullable Object item, Lent lent) {
        List<@Nullable Object> pair = Json.list(item);
        if (pair.size() != 2) {
            throw Json.unread();
        }
        String name = Json.text(pair.get(0));
        return new AbstractMap.SimpleImmutableEntry<>(name, lent.text(pair.get(1)));
    }

    /** What it sends. */
    public Signal signal() {
        return signal;
    }

    /** How many records it sends: spans, points or log records. */
    public int records() {
        return records;
    }

    /** The host it is sent to. */
    public String host() {
        return host;
    }

    /** The request's method. */
    public String method() {
        return method;
    }

    /** The whole address it is sent to, bound to the hosts its endpoint's is. */
    public SecretText url() {
        return url;
    }

    /**
     * The headers the request carries, in their order, each secret bound as its endpoint had it:
     * a sender that follows a redirect asks {@link SecretText#carried} where they may go.
     */
    public List<Map.Entry<String, SecretText>> headers() {
        return headers;
    }

    /** What it sends, a copy. */
    public byte[] body() {
        return body.clone();
    }

    /** The most bytes of the answer that are read, or none where it does not say. */
    public @Nullable Integer most() {
        return most;
    }

    @Override
    public String toString() {
        return "Export(" + records + " " + Word.of(signal) + " to " + host + ")";
    }
}
