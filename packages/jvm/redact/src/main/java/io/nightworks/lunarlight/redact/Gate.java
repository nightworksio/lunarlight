package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.util.List;

/**
 * Looks for known secrets in a text before it is written, however the text writes them: as they
 * are, and as JSON, URLs, forms, XML, Base64, hexadecimal, quoted-printable and UTF-16 write one,
 * broken over lines or not. It reads no other encoding, such as Base32. It shares no code with the
 * redactor, so a fault of one is not hidden by the other.
 */
public final class Gate implements AutoCloseable {
    static final String FREE = "lunarlight_gate_free";

    private final Kept kept;

    /**
     * The gate of {@code secrets}. A blank one is left out, as it is in every text.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code known} where they are too
     *     many, or too long, to be looked for at once
     */
    public Gate(List<Secret> secrets) {
        Given.here(secrets, "secrets");
        Lent lent = new Lent();
        for (Secret secret : secrets) {
            lent.place(secret);
        }
        kept =
                PackageEngine.ENGINE.keep(
                        frame ->
                                frame.call("lunarlight_gate_new")
                                        .pointers(lent.handles(frame))
                                        .made(FREE));
    }

    Gate(Kept kept) {
        this.kept = kept;
    }

    private Frame.Call call(Frame frame, String function) {
        return frame.call(function).handle(kept.in(frame));
    }

    /** Whether {@code text} holds a secret. */
    public boolean finds(byte[] text) {
        Given.here(text, "text");
        return PackageEngine.ENGINE.run(
                frame -> call(frame, "lunarlight_gate_finds").bytes(text).holds());
    }

    /**
     * {@code text}, checked.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code leak} where it holds a
     *     secret, which it does not name
     */
    public Checked check(String text) {
        Given.here(text, "text");
        return new Checked(
                PackageEngine.ENGINE.run(
                        frame -> call(frame, "lunarlight_gate_check").text(text).answered()));
    }

    /** {@code text} redacted by {@code redactor} and checked, as {@link #check} checks it. */
    public Checked redacted(Redactor redactor, String text) {
        Given.here(redactor, "redactor");
        Given.here(text, "text");
        return new Checked(
                PackageEngine.ENGINE.run(
                        frame ->
                                call(frame, "lunarlight_gate_redacted")
                                        .handle(redactor.kept().in(frame))
                                        .text(text)
                                        .answered()));
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }

    /**
     * A text a gate found no secret in. Only a gate makes one, so what takes one takes a text that
     * was checked.
     */
    public static final class Checked {
        private final String text;

        private Checked(String text) {
            this.text = text;
        }

        /** The text. */
        public String text() {
            return text;
        }

        /** The text. */
        @Override
        public String toString() {
            return text;
        }
    }
}
