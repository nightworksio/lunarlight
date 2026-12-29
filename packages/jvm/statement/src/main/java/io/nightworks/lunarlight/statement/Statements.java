package io.nightworks.lunarlight.statement;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** Every statement of a file, and whether each one's entries come to its balances. */
public final class Statements {
    private final String format;
    private final List<Map<String, @Nullable Object>> listed;
    private final List<Check> checks;

    private Statements(Answer read) {
        format = read.text("format");
        listed = read.each("statements", Json::object);
        checks = read.each("checks", Check::read);
        if (checks.size() != listed.size()) {
            throw Json.unread();
        }
    }

    /**
     * Every statement of the file {@code bytes}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where it cannot be read, of the reader's
     *     kind, such as {@code malformed}, with words that name a line or a limit and nothing of
     *     the file
     */
    public static Statements read(byte[] bytes, Options options) {
        Given.here(bytes, "bytes");
        Given.here(options, "options");
        Object read =
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_statement_read")
                                        .bytes(bytes)
                                        .text(options.toString())
                                        .read());
        return new Statements(Answer.of(read));
    }

    /** The name of the format {@code bytes} are in, or none, without reading them whole. */
    public static @Nullable String detect(byte[] bytes) {
        Given.here(bytes, "bytes");
        return PackageEngine.ENGINE.run(
                frame -> frame.call("lunarlight_statement_detect").bytes(bytes).answeredOrNone());
    }

    /** The name of every format, in the order {@link #detect} tries them. */
    public static List<String> formats() {
        return Json.texts(
                PackageEngine.ENGINE.run(
                        frame -> frame.call("lunarlight_statement_formats").read()));
    }

    /**
     * The format {@code name} names, by the name every language has for it.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where there is
     *     none
     */
    public static String format(String name) {
        Given.here(name, "name");
        return PackageEngine.ENGINE.run(
                frame -> frame.call("lunarlight_statement_format").text(name).answered());
    }

    /** The name of the format it was read as. */
    public String format() {
        return format;
    }

    /**
     * Each statement, by the names of {@code vectors/README.md}: a text, a {@code Long}, a flag, or
     * a list or a map of those.
     */
    public List<Map<String, @Nullable Object>> statements() {
        return listed;
    }

    /** Whether the entries of each come to its balances, in the order of the statements. */
    public List<Check> checks() {
        return checks;
    }

    /** Its format and how many there are, and nothing of an account. */
    @Override
    public String toString() {
        return listed.size() + " statements of " + format;
    }
}
