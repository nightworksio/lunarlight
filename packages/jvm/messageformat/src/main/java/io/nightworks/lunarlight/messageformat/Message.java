package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.internal.Word;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** A message that was read, and has nothing wrong with it. Any number of threads may write one. */
public final class Message implements AutoCloseable {
    private final Kept kept;

    private Message(Kept kept) {
        this.kept = kept;
    }

    /**
     * The message {@code text} writes.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where something is wrong with it, of the
     *     first problem's kind; {@link Problem#of} has every one
     */
    public static Message parse(String text, Syntax syntax) {
        Given.here(text, "text");
        Given.here(syntax, "syntax");
        return new Message(
                PackageEngine.ENGINE.keep(
                        frame ->
                                frame.call("lunarlight_message_parse")
                                        .text(text)
                                        .text(Word.of(syntax))
                                        .made("lunarlight_message_free")));
    }

    Frame.Call call(Frame frame, String function) {
        return frame.call(function).handle(kept.in(frame));
    }

    /** Its arguments, by name. */
    public Map<String, Argument> arguments() {
        Object read = PackageEngine.ENGINE.run(
                frame -> call(frame, "lunarlight_message_arguments").read());
        Map<String, Argument> arguments = new LinkedHashMap<>();
        Json.object(read)
                .forEach((name, argument) -> arguments.put(name, new Argument(argument)));
        return Collections.unmodifiableMap(arguments);
    }

    /**
     * What someone should look at in it, written for {@code locale}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where the locale
     *     is no language tag
     */
    public List<Finding> check(String locale) {
        Given.here(locale, "locale");
        return Json.each(
                PackageEngine.ENGINE.run(
                        frame -> call(frame, "lunarlight_message_check").text(locale).read()),
                Finding::read);
    }

    /** What someone should look at in it, as a translation of {@code source}. */
    public List<Finding> compare(Message source) {
        Given.here(source, "source");
        return Json.each(
                PackageEngine.ENGINE.run(
                        frame ->
                                call(frame, "lunarlight_message_compare")
                                        .handle(source.kept.in(frame))
                                        .read()),
                Finding::read);
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }
}
