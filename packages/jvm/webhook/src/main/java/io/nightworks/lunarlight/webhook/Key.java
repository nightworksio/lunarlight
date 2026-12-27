package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** A key a delivery is signed with. It is printed as the secret it was made from. */
public final class Key {
    private final String form;
    private final Secret secret;
    private final @Nullable String id;

    private Key(String form, Secret secret, @Nullable String id) {
        this.form = form;
        this.secret = secret;
        this.id = id;
    }

    /** The shared key, or the public one, {@code secret} writes as its sender hands it out. */
    public static Key of(Secret secret) {
        Given.here(secret, "secret");
        return new Key("secret", secret, null);
    }

    /** The private key {@code pem} writes, for a scheme that signs with one. */
    public static Key ofPrivate(Secret pem) {
        Given.here(pem, "pem");
        return new Key("pem", pem, null);
    }

    /** The same, which a scheme that names its keys calls {@code id}. */
    public Key id(String id) {
        Given.here(id, "id");
        return new Key(form, secret, id);
    }

    Map<String, Object> written(Lent lent) {
        Map<String, Object> written = new LinkedHashMap<>();
        written.put(form, lent.place(secret));
        if (id != null) {
            written.put("id", id);
        }
        return written;
    }

    @Override
    public String toString() {
        return secret.toString();
    }
}
