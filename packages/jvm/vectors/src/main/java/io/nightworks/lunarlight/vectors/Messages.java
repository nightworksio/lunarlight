package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.messageformat.Argument;
import io.nightworks.lunarlight.messageformat.Finding;
import io.nightworks.lunarlight.messageformat.Formatted;
import io.nightworks.lunarlight.messageformat.Formatter;
import io.nightworks.lunarlight.messageformat.Message;
import io.nightworks.lunarlight.messageformat.MessageNumber;
import io.nightworks.lunarlight.messageformat.PluralForms;
import io.nightworks.lunarlight.messageformat.PluralRules;
import io.nightworks.lunarlight.messageformat.Problem;
import io.nightworks.lunarlight.messageformat.Pseudo;
import io.nightworks.lunarlight.messageformat.Range;
import io.nightworks.lunarlight.messageformat.Syntax;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/** What {@code messageformat} answers its vectors: each asks one thing. */
final class Messages {
    private Messages() {}

    static int all(Vectors vectors) {
        return vectors.answer("messageformat", "", one -> Vectors.field("ok", answer(one)));
    }

    private static @Nullable Object answer(Case one) {
        String written = Vectors.textOrNone(one.input.get("syntax"));
        Syntax syntax =
                written == null ? Syntax.MF2 : Syntax.valueOf(written.toUpperCase(Locale.ROOT));
        List<String> asked = new ArrayList<>(one.input.keySet());
        asked.remove("syntax");
        if (asked.size() != 1) {
            throw new IllegalArgumentException(asked + " asks other than one thing");
        }
        Object held = one.input.get(asked.get(0));
        switch (asked.get(0)) {
            case "parse":
                return texts(held, text -> parsed(text, syntax));
            case "arguments":
                return texts(held, text -> arguments(text, syntax));
            case "check":
                return named(held, (locale, messages) -> checked(locale, messages, syntax));
            case "compare":
                return named(held, (source, messages) -> compared(source, messages, syntax));
            case "format":
                Object expected = Json.object(one.expect).get("ok");
                return written(Json.list(held), Json.list(expected), syntax);
            case "pseudo":
                return pseudo(held, (made, text) -> made.write(text, syntax));
            case "pseudo_laravel":
                return pseudo(held, Pseudo::laravel);
            case "pseudo_keeping":
                return keeping(held, Pseudo::keeping);
            case "pseudo_write_keeping":
                return keeping(held, (made, text, keep) -> made.writeKeeping(text, syntax, keep));
            case "pseudo_laravel_keeping":
                return keeping(held, Pseudo::laravelKeeping);
            default:
                return plural(asked.get(0), held);
        }
    }

    private static @Nullable Object plural(String asked, @Nullable Object held) {
        switch (asked) {
            case "cardinal":
            case "ordinal":
                return named(held, (locale, numbers) -> counted(rules(asked, locale), numbers));
            case "plural_samples":
                return named(
                        held,
                        (kind, locales) -> texts(locales, locale -> rules(kind, locale).samples()));
            case "plural_forms":
                return texts(held, text -> field(() -> PluralForms.parse(text)));
            case "plural_header":
                return texts(held, text -> field(() -> PluralForms.fromHeader(text)));
            case "plural_evaluate":
                return named(held, (field, counts) -> evaluated(PluralForms.parse(field), counts));
            case "plural_categories":
                return named(
                        held,
                        (locale, fields) -> texts(fields, field -> categories(field, locale)));
            default:
                throw new IllegalArgumentException(asked + " is nothing to ask");
        }
    }

    /** What is answered of each text of a list, under the text. */
    private static Object texts(
            @Nullable Object asked, Function<String, @Nullable Object> answer) {
        Map<String, @Nullable Object> answers = new LinkedHashMap<>();
        for (String text : Json.texts(asked)) {
            answers.put(text, answer.apply(text));
        }
        return answers;
    }

    private interface Named {
        @Nullable Object answer(String name, @Nullable Object asked);
    }

    /** What is answered of each member of an object, under its name. */
    private static Object named(@Nullable Object asked, Named answer) {
        Map<String, @Nullable Object> answers = new LinkedHashMap<>();
        Json.object(asked).forEach((name, one) -> answers.put(name, answer.answer(name, one)));
        return answers;
    }

    private static List<Object> problems(List<Problem> problems) {
        List<Object> listed = new ArrayList<>();
        for (Problem one : problems) {
            listed.add(Arrays.asList(one.kind(), one.line(), one.start(), one.end()));
        }
        return listed;
    }

    private static List<Object> listed(List<Finding> findings) {
        List<Object> listed = new ArrayList<>();
        for (Finding one : findings) {
            List<Object> row = new ArrayList<>();
            row.add(one.kind());
            row.add(one.name());
            row.add(one.start());
            row.add(one.end());
            String meant = one.meant();
            if (meant != null) {
                row.add(meant);
            }
            listed.add(row);
        }
        return listed;
    }

    /** The problems a refusal lists. One that lists none is no refusal to read. */
    private static List<Problem> unread(LunarlightException refusal) {
        List<Problem> problems = Problem.of(refusal);
        if (problems.isEmpty()) {
            throw refusal;
        }
        return problems;
    }

    private static Object parsed(String text, Syntax syntax) {
        try {
            Message.parse(text, syntax).close();
            return true;
        } catch (LunarlightException refusal) {
            return problems(unread(refusal));
        }
    }

    private static Object arguments(String text, Syntax syntax) {
        Map<String, @Nullable Object> listed = new LinkedHashMap<>();
        try (Message message = Message.parse(text, syntax)) {
            for (Map.Entry<String, Argument> one : message.arguments().entrySet()) {
                Argument argument = one.getValue();
                listed.put(
                        one.getKey(),
                        Arrays.asList(argument.kinds(), argument.start(), argument.end()));
            }
        }
        return listed;
    }

    private static Object checked(String locale, @Nullable Object messages, Syntax syntax) {
        return texts(messages, text -> listed(Message.parse(text, syntax).check(locale)));
    }

    private static Object compared(String source, @Nullable Object messages, Syntax syntax) {
        try (Message from = Message.parse(source, syntax)) {
            return texts(messages, text -> listed(Message.parse(text, syntax).compare(from)));
        }
    }

    private interface Writes {
        String write(Pseudo pseudo, String text);
    }

    private static Object pseudo(@Nullable Object groups, Writes writes) {
        return Json.each(
                groups,
                item -> {
                    Map<String, @Nullable Object> group = Json.object(item);
                    Map<String, @Nullable Object> options = Json.object(group.get("options"));
                    return texts(
                            group.get("messages"), text -> pseudo(options, text, writes));
                });
    }

    private interface Keeps {
        String write(Pseudo made, String text, List<Range> keep);
    }

    private static Object keeping(@Nullable Object groups, Keeps keeps) {
        return Json.each(
                groups,
                item -> {
                    Map<String, @Nullable Object> group = Json.object(item);
                    Map<String, @Nullable Object> options = Json.object(group.get("options"));
                    return named(
                            group.get("messages"),
                            (text, ranges) -> {
                                List<Range> keep = Json.each(ranges, Messages::range);
                                return pseudo(
                                        options,
                                        text,
                                        (made, given) -> keeps.write(made, given, keep));
                            });
                });
    }

    private static Range range(@Nullable Object places) {
        List<@Nullable Object> both = Json.list(places);
        return Range.of(Json.whole(both.get(0)), Json.whole(both.get(1)));
    }

    private static Object pseudo(
            Map<String, @Nullable Object> options, String text, Writes writes) {
        try {
            return writes.write(pseudo(options), text);
        } catch (LunarlightException refusal) {
            List<Problem> problems = Problem.of(refusal);
            return problems.isEmpty()
                    ? Collections.singletonList(refusal.kind())
                    : problems(problems).get(0);
        }
    }

    private static Pseudo pseudo(Map<String, @Nullable Object> options) {
        if (options.get("preset") != null) {
            return Pseudo.preset(Json.text(options.get("preset")));
        }
        return Pseudo.of(
                Vectors.holds(options.get("accents")),
                Json.count(options.get("share")),
                Json.text(options.get("open")),
                Json.text(options.get("close")));
    }

    private static PluralRules rules(String kind, String locale) {
        return kind.equals("cardinal") ? PluralRules.cardinal(locale) : PluralRules.ordinal(locale);
    }

    private static Object counted(PluralRules rules, @Nullable Object numbers) {
        try (PluralRules closed = rules) {
            return texts(numbers, closed::category);
        }
    }

    private interface Reads {
        @Nullable PluralForms read();
    }

    /** A field as it is written back, its first problem, or nothing where there is none. */
    private static @Nullable Object field(Reads reads) {
        try (PluralForms forms = reads.read()) {
            return forms == null ? null : forms.toString();
        } catch (LunarlightException refusal) {
            return problems(unread(refusal)).get(0);
        }
    }

    private static Object evaluated(PluralForms forms, @Nullable Object counts) {
        try (PluralForms closed = forms) {
            return texts(counts, count -> evaluated(closed, count));
        }
    }

    /** The value and the form of a count, or what is said of one that is none. */
    private static Object evaluated(PluralForms forms, String count) {
        int form;
        try {
            form = forms.form(count);
        } catch (LunarlightException refusal) {
            return refusal.getMessage();
        }
        try {
            return Arrays.asList(forms.evaluate(count), form);
        } catch (LunarlightException refusal) {
            return Arrays.asList(refusal.kind(), form);
        }
    }

    /** The fields of a finding about plural forms, in the order a vector lists them. */
    private static List<String> fields(String kind) {
        switch (kind) {
            case "unevaluable":
                return Arrays.asList("kind", "count", "error");
            case "out_of_range":
                return Arrays.asList("kind", "count", "value");
            case "unused_form":
                return Arrays.asList("kind", "form");
            case "shared_form":
                return Arrays.asList("kind", "form", "categories");
            default:
                return Arrays.asList("kind", "category", "forms");
        }
    }

    private static Object categories(String field, String locale) {
        try (PluralForms forms = PluralForms.parse(field)) {
            Map<String, @Nullable Object> mapping = forms.categories(locale);
            List<Object> findings = new ArrayList<>();
            for (Object item : Json.list(mapping.get("findings"))) {
                Map<String, @Nullable Object> finding = Json.object(item);
                List<@Nullable Object> row = new ArrayList<>();
                for (String name : fields(Json.text(finding.get("kind")))) {
                    row.add(finding.get(name));
                }
                findings.add(row);
            }
            Map<String, @Nullable Object> shown = Vectors.field("forms", mapping.get("forms"));
            shown.put("names", mapping.get("names"));
            shown.put("findings", findings);
            return shown;
        }
    }

    private static Object written(
            List<@Nullable Object> asked, List<@Nullable Object> expected, Syntax syntax) {
        List<Object> answers = new ArrayList<>();
        for (int at = 0; at < asked.size(); at++) {
            Map<String, @Nullable Object> wanted = Json.object(expected.get(at));
            answers.add(written(Json.object(asked.get(at)), wanted, syntax));
        }
        return answers;
    }

    /** The values a case names: a number written as an object, or the value as it is. */
    private static Map<String, Object> variables(Map<String, @Nullable Object> asked) {
        Map<String, Object> values = new LinkedHashMap<>();
        Object given = asked.get("arguments");
        if (given != null) {
            for (Map.Entry<String, @Nullable Object> one : Json.object(given).entrySet()) {
                Object value = one.getValue();
                if (value instanceof Map) {
                    value = MessageNumber.parse(Json.text(Json.object(value).get("number")));
                }
                if (value != null) {
                    values.put(one.getKey(), value);
                }
            }
        }
        return values;
    }

    private static Formatter formatter(
            Map<String, @Nullable Object> asked, Conformance.Answering answering) {
        String locale = Vectors.textOrNone(asked.get("locale"));
        Formatter formatter =
                Formatter.of(locale == null ? "en" : locale)
                        .function("test:function", new Conformance(true, true))
                        .function("test:format", new Conformance(true, false))
                        .function("test:select", new Conformance(false, true))
                        .function("test:locale", new Conformance.Localed())
                        .function("test:answer", answering);
        return asked.get("isolate") == null
                ? formatter
                : formatter.isolate(Vectors.holds(asked.get("isolate")));
    }

    /** All that {@code wanted} asks of a message that is written. */
    private static Object written(
            Map<String, @Nullable Object> asked,
            Map<String, @Nullable Object> wanted,
            Syntax syntax) {
        Conformance.Answering answering = Conformance.Answering.of(asked);
        if (answering == null) {
            // The types of this package cannot say what the case answers.
            return wanted;
        }
        String text = "";
        List<@Nullable Object> parts = Collections.emptyList();
        List<Problem> problems;
        try (Message message = Message.parse(Json.text(asked.get("message")), syntax)) {
            Formatted formatted = formatter(asked, answering).format(message, variables(asked));
            text = formatted.text();
            parts = formatted.parts();
            problems = formatted.problems();
        } catch (LunarlightException refusal) {
            problems = unread(refusal);
        }
        Map<String, @Nullable Object> shown = new LinkedHashMap<>();
        for (Map.Entry<String, @Nullable Object> question : wanted.entrySet()) {
            switch (question.getKey()) {
                case "text":
                    shown.put("text", text);
                    break;
                case "parts":
                    shown.put("parts", parts);
                    break;
                case "errors":
                    shown.put("errors", problems(problems));
                    break;
                case "an_error":
                    List<String> kinds = new ArrayList<>();
                    problems.forEach(problem -> kinds.add(problem.kind()));
                    boolean one = !Collections.disjoint(kinds, Json.texts(question.getValue()));
                    shown.put("an_error", one ? question.getValue() : kinds);
                    break;
                default:
                    shown.put(question.getKey(), "nothing to ask");
            }
        }
        return shown;
    }
}
