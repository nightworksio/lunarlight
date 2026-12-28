package io.nightworks.lunarlight.secret;

import io.nightworks.lunarlight.internal.Given;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** A header whose value may carry a credential. */
public final class SecretHeader {
    private final String name;
    private final SecretText value;

    private SecretHeader(String name, SecretText value) {
        this.name = name;
        this.value = value;
    }

    /** The header {@code name} with {@code value}. */
    public static SecretHeader of(String name, SecretText value) {
        Given.here(name, "name");
        Given.here(value, "value");
        return new SecretHeader(name, value);
    }

    /** Its name, as it was given. */
    public String name() {
        return name;
    }

    /** Its value, the credentials in it. */
    public SecretText value() {
        return value;
    }

    /**
     * Whether what shows a header of this name withholds its value, since the name says that it is
     * a credential, as those of {@code Authorization} and {@code X-Api-Key} do.
     */
    public static boolean withholds(String name) {
        Given.here(name, "name");
        return HeaderNames.withholds(name);
    }

    /**
     * Each of {@code headers} as its {@link #toString} shows it, where the lines of one header are
     * read as the one list they are: a credential given as a {@code Sec-WebSocket-Protocol} may
     * stand in another line than its name.
     */
    public static List<String> shown(Collection<SecretHeader> headers) {
        Given.here(headers, "headers");
        HeaderValues values = new HeaderValues();
        List<String> shown = new ArrayList<>();
        for (SecretHeader header : headers) {
            shown.add(header.name + ": " + values.shown(header.name, header.value));
        }
        return shown;
    }

    /** Whether the other is the same header, its name spelled the same. */
    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof SecretHeader
                && name.equals(((SecretHeader) other).name)
                && value.equals(((SecretHeader) other).value);
    }

    /** The same for every value, as a hash of one would tell something of its secrets. */
    @Override
    public int hashCode() {
        return name.hashCode();
    }

    /**
     * The name, and the value with its secrets redacted. Where the name says the value is a
     * credential, as {@code Authorization} does, what was given as plain text is withheld too, and
     * a URL, as in {@code Location}, is shown by {@link SecretText#withoutCredentials}. Where
     * several are shown, see {@link #shown}.
     */
    @Override
    public String toString() {
        return shown(Collections.singletonList(this)).get(0);
    }
}
