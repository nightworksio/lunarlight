package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.messageformat.FunctionException;
import io.nightworks.lunarlight.messageformat.Input;
import io.nightworks.lunarlight.messageformat.MessageFunction;
import io.nightworks.lunarlight.messageformat.MessageNumber;
import io.nightworks.lunarlight.messageformat.Resolved;
import io.nightworks.lunarlight.messageformat.Selection;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * A function of MessageFormat 2's conformance suite, as an application's own: {@code
 * :test:function} writes and selects, {@code :test:format} only writes and {@code :test:select}
 * only selects.
 */
final class Conformance implements MessageFunction {
    private static final List<String> FAILS =
            Arrays.asList("", "never", "select", "format", "always");

    private final boolean writes;
    private final boolean selects;

    Conformance(boolean writes, boolean selects) {
        this.writes = writes;
        this.selects = selects;
    }

    private static MessageNumber number(@Nullable Input operand) {
        Object value = operand == null ? null : operand.value();
        if (value instanceof MessageNumber) {
            return (MessageNumber) value;
        }
        if (value instanceof String && isNumber((String) value)) {
            return MessageNumber.parse((String) value);
        }
        throw new FunctionException(FunctionException.Kind.BAD_OPERAND);
    }

    private static boolean isNumber(String text) {
        try {
            MessageNumber.parse(text);
            return true;
        } catch (LunarlightException refusal) {
            if (refusal.kind().equals(LunarlightException.FAULT)) {
                throw refusal;
            }
            return false;
        }
    }

    /** The text of an option, empty where it is not there. A list is none an option takes. */
    private static String option(Map<String, Input> options, String name) {
        Input option = options.get(name);
        return option == null ? "" : option.toString();
    }

    @Override
    public Resolved format(Call call) {
        Input operand = call.operand();
        MessageNumber number = number(operand);
        Map<String, Input> options = new LinkedHashMap<>();
        if (operand != null) {
            options.putAll(operand.options());
        }
        options.putAll(call.options());
        String[] sides = number.toString().split("\\.", 2);
        String fraction = sides.length == 2 ? sides[1] : "0";
        String text;
        switch (option(options, "decimalPlaces")) {
            case "":
            case "0":
                text = sides[0];
                break;
            case "1":
                text = sides[0] + "." + fraction.charAt(0);
                break;
            default:
                throw new FunctionException(FunctionException.Kind.BAD_OPTION);
        }
        Input value = Input.of(number);
        for (Map.Entry<String, Input> option : options.entrySet()) {
            value = value.option(option.getKey(), option.getValue());
        }
        String fails = option(options, "fails");
        boolean stops = !writes || fails.equals("format") || fails.equals("always");
        Resolved resolved =
                stops
                        ? Resolved.unwritten(value, FunctionException.Kind.BAD_OPTION)
                        : Resolved.of(value, text);
        if (selects) {
            resolved = resolved.selecting();
        }
        return FAILS.contains(fails)
                ? resolved
                : resolved.errors(Collections.singletonList(FunctionException.Kind.BAD_OPTION));
    }

    @Override
    public Selection select(Input value, List<String> keys, String locale) {
        String fails = option(value.options(), "fails");
        if (fails.equals("select") || fails.equals("always")) {
            throw new FunctionException(FunctionException.Kind.BAD_SELECTOR);
        }
        List<String> matches = new ArrayList<>();
        if (number(value).toString().equals("1")) {
            if (option(value.options(), "decimalPlaces").equals("1") && keys.contains("1.0")) {
                matches.add("1.0");
            }
            if (keys.contains("1")) {
                matches.add("1");
            }
        }
        List<String> bad = new ArrayList<>(keys);
        bad.removeIf(Conformance::isNumber);
        return Selection.of(matches).bad(bad);
    }

    /** {@code :test:locale}, which matches the key that is the locale it is given. */
    static final class Localed implements MessageFunction {
        @Override
        public Resolved format(Call call) {
            Input operand = call.operand();
            if (operand == null || operand.value() instanceof List) {
                throw new FunctionException(FunctionException.Kind.BAD_OPERAND);
            }
            return Resolved.of(Input.of(operand.value()), operand.toString()).selecting();
        }

        @Override
        public Selection select(Input value, List<String> keys, String locale) {
            List<String> matches = new ArrayList<>(keys);
            matches.retainAll(Collections.singletonList(locale));
            return Selection.of(matches);
        }
    }

    /** {@code :test:answer}, which answers what a case holds. */
    static final class Answering implements MessageFunction {
        private final Resolved resolved;
        private final Selection selection;

        private Answering(Resolved resolved, Selection selection) {
            this.resolved = resolved;
            this.selection = selection;
        }

        /** What a case answers, or none where the types of the package cannot say it. */
        static @Nullable Answering of(Map<String, @Nullable Object> asked) {
            try {
                Object answer = asked.get("answer");
                Object chosen = asked.get("selection");
                return new Answering(
                        answer == null ? Resolved.text("") : resolved(answer),
                        chosen == null ? Selection.of(new ArrayList<>()) : selection(chosen));
            } catch (LunarlightException | IllegalArgumentException unsaid) {
                return null;
            }
        }

        private static void only(Map<String, @Nullable Object> given, String... names) {
            if (!Arrays.asList(names).containsAll(given.keySet()) || given.containsValue(null)) {
                throw new IllegalArgumentException("a member is of no type of the package's");
            }
        }

        private static Resolved resolved(Object answer) {
            if (answer instanceof String) {
                return Resolved.text((String) answer);
            }
            Map<String, @Nullable Object> given = Json.object(answer);
            only(given, "value", "text", "options", "direction", "selects", "errors");
            Input value = input(given.get("value"), given.get("options"));
            Resolved resolved;
            if (given.get("text") instanceof Map) {
                Map<String, @Nullable Object> stopped = Json.object(given.get("text"));
                only(stopped, "error");
                resolved = Resolved.unwritten(value, kind(stopped.get("error")));
            } else {
                resolved = Resolved.of(value, Json.text(given.get("text")));
            }
            if (given.get("direction") != null) {
                String direction = Json.text(given.get("direction")).toUpperCase(Locale.ROOT);
                resolved = resolved.direction(Resolved.Direction.valueOf(direction));
            }
            if (Vectors.holds(given.get("selects"))) {
                resolved = resolved.selecting();
            }
            return given.get("errors") == null
                    ? resolved
                    : resolved.errors(Json.each(given.get("errors"), Answering::kind));
        }

        private static FunctionException.Kind kind(@Nullable Object written) {
            return FunctionException.Kind.valueOf(Json.text(written).toUpperCase(Locale.ROOT));
        }

        private static Input input(@Nullable Object value, @Nullable Object options) {
            if (value == null) {
                throw new IllegalArgumentException("a function resolves to a value");
            }
            Input input = Input.of(value);
            if (options != null) {
                for (Map.Entry<String, @Nullable Object> one : Json.object(options).entrySet()) {
                    Map<String, @Nullable Object> option = Json.object(one.getValue());
                    only(option, "value", "options");
                    Input read = input(option.get("value"), option.get("options"));
                    input = input.option(one.getKey(), read);
                }
            }
            return input;
        }

        private static Selection selection(Object chosen) {
            Map<String, @Nullable Object> given = Json.object(chosen);
            only(given, "matches", "bad");
            Selection selection = Selection.of(Json.texts(given.get("matches")));
            Object bad = given.get("bad");
            return bad == null ? selection : selection.bad(Json.texts(bad));
        }

        @Override
        public Resolved format(Call call) {
            return resolved;
        }

        @Override
        public Selection select(Input value, List<String> keys, String locale) {
            return selection;
        }
    }
}
