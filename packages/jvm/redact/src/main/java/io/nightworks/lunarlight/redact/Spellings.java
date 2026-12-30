package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.util.List;

/**
 * The ways a value is written in a text: as it is and as Base64 writes it. A redactor reads a URL's,
 * a form's and JSON's escapes itself.
 */
public final class Spellings {
    private Spellings() {}

    /**
     * {@code value} in the spelling {@code spelling}, such as {@code written}, {@code base64} or
     * {@code base64url}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where there is none of that name, with
     *     the one it most likely meant
     */
    public static String spelled(String value, String spelling) {
        Given.here(value, "value");
        Given.here(spelling, "spelling");
        return FullEngine.run(
                frame ->
                        frame.call("lunarlight_redact_spelled")
                                .text(spelling)
                                .text(value)
                                .answered());
    }

    /** {@code secret} in every spelling, each a secret of its name. A blank one has none. */
    public static List<Secret> of(Secret secret) {
        Given.here(secret, "secret");
        return all(secret, false);
    }

    /** The same, each also in lower case and in upper case. */
    public static List<Secret> inEitherCase(Secret secret) {
        Given.here(secret, "secret");
        return all(secret, true);
    }

    private static List<Secret> all(Secret secret, boolean eitherCase) {
        Object spelled =
                FullEngine.run(
                        frame ->
                                Lent.value(
                                                secret,
                                                value ->
                                                        frame.call("lunarlight_redact_spellings")
                                                                .bytes(value))
                                        .flag(eitherCase)
                                        .read());
        return Json.each(spelled, value -> secret.derived(Json.text(value)));
    }
}
