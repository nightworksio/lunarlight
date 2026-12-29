package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.time.Instant;
import java.util.List;

/**
 * The ways a value is written in a text: as it is and as Base64 writes it. A redactor reads a URL's,
 * a form's and JSON's escapes itself.
 */
public final class Spellings {
    private static final String FREE = "lunarlight_secret_free";

    private Spellings() {}

    /**
     * {@code value} in the spelling {@code spelling}, such as {@code written}, {@code base64} or
     * {@code base64url}. The value is lent as a secret, and its spelling handed back as one.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where there is none of that name, with
     *     the one it most likely meant
     */
    public static String spelled(String value, String spelling) {
        Given.here(value, "value");
        Given.here(spelling, "spelling");
        Secret held = Secret.of(value);
        return FullEngine.run(
                frame -> {
                    Handle one =
                            frame.call("lunarlight_redact_spelled")
                                    .text(spelling)
                                    .owned(Lent.handle(frame, held))
                                    .made(FREE);
                    try {
                        return Lent.back(frame, one).exposeText();
                    } finally {
                        one.close();
                    }
                });
    }

    /**
     * {@code secret} in every spelling, each a secret made from it: of its name, bound to its hosts
     * and expiring when it does. A blank one has none.
     */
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
        List<byte[]> spelled =
                FullEngine.run(
                        frame -> {
                            Handle list =
                                    frame.call("lunarlight_redact_spellings")
                                            .owned(Lent.handle(frame, secret))
                                            .flag(eitherCase)
                                            .made("lunarlight_secret_list_free");
                            try {
                                return Lent.values(frame, list);
                            } finally {
                                list.close();
                            }
                        });
        return Redactor.held(spelled, value -> madeFrom(secret, value));
    }

    /** A secret of {@code value} made from {@code secret}: its name, its hosts and its expiry. */
    private static Secret madeFrom(Secret secret, byte[] value) {
        Secret made = secret.derived(value);
        Instant expires = secret.expires();
        return expires == null ? made : made.expires(expires);
    }
}
