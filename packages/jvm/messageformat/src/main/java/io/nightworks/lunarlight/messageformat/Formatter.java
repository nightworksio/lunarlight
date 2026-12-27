package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Writes messages for a locale. Each setter answers a copy, and any number of threads may ask one.
 */
public final class Formatter {
    private static final String LOCALE_NAME = "locale";

    private final String locale;
    private final @Nullable Boolean isolate;
    private final Map<String, MessageFunction> functions;

    private Formatter(
            String locale, @Nullable Boolean isolate, Map<String, MessageFunction> functions) {
        this.locale = locale;
        this.isolate = isolate;
        this.functions = functions;
    }

    /** What writes messages for {@code locale}. */
    public static Formatter of(String locale) {
        Given.here(locale, LOCALE_NAME);
        return new Formatter(locale, null, Collections.emptyMap());
    }

    /**
     * With whether the characters are written that keep a value's direction from moving the text
     * around it. Unless it is set, they are in MessageFormat 2 and not in ICU's.
     */
    public Formatter isolate(boolean isolate) {
        return new Formatter(locale, isolate, functions);
    }

    /** With a function of the application's own, by the name a message calls it. */
    public Formatter function(String name, MessageFunction function) {
        Given.here(name, "name");
        Given.here(function, "function");
        Map<String, MessageFunction> more = new LinkedHashMap<>(functions);
        more.put(name, function);
        return new Formatter(locale, isolate, more);
    }

    /**
     * {@code message} written with {@code arguments}, each a value {@link Input#of} takes.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where an
     *     argument is none, or the locale is no language tag
     */
    public Formatted format(Message message, Map<String, ?> arguments) {
        Given.here(message, "message");
        Given.here(arguments, "arguments");
        Map<String, Object> values = new LinkedHashMap<>();
        arguments.forEach((name, value) -> values.put(name, Input.written(value)));
        Map<String, Object> request = new LinkedHashMap<>();
        request.put(LOCALE_NAME, locale);
        request.put("arguments", values);
        request.put("functions", new ArrayList<>(functions.keySet()));
        if (isolate != null) {
            request.put("isolate", isolate);
        }
        String written =
                FullEngine.run(
                        frame ->
                                message.call(frame, "lunarlight_message_format")
                                        .json(request)
                                        .asking(this::answered));
        return new Formatted(Answer.of(Json.read(written)));
    }

    private String answered(String asked) {
        Answer question = Answer.of(Json.read(asked));
        MessageFunction function = functions.get(question.text("name"));
        if (function == null) {
            throw Json.unread();
        }
        Object answer;
        try {
            if (question.text("call").equals("select")) {
                answer =
                        function.select(
                                        question.read("value", Input::read),
                                        question.read("keys", Json::texts),
                                        question.text(LOCALE_NAME))
                                .written();
            } else {
                answer = function.format(new MessageFunction.Call(question)).written();
            }
        } catch (FunctionException refused) {
            return Json.write(Collections.singletonMap("error", Word.of(refused.kind())));
        }
        return Json.write(Collections.singletonMap("ok", answer));
    }
}
