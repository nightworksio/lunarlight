package io.nightworks.lunarlight.egress;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** A handshake the policy lets be sent. */
public final class Opened {
    private final SecretText url;
    private final @Nullable List<String> addresses;

    Opened(Answer read, Lent lent) {
        url = read.read("url", lent::text);
        addresses = addresses(read);
    }

    static @Nullable List<String> addresses(Answer read) {
        return read.orNone("addresses", Json::texts);
    }

    /** The URL as it is sent to, with each secret the handshake's had. */
    public SecretText url() {
        return url;
    }

    /** The addresses it may be sent to and nothing else, as {@link Passed#addresses} has them. */
    public @Nullable List<String> addresses() {
        return addresses;
    }

    /** Its address, without what it may carry, and where that is reached. */
    @Override
    public String toString() {
        return url.withoutCredentials() + (addresses == null ? "" : " at " + addresses);
    }
}
