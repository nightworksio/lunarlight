package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.statement.Check;
import io.nightworks.lunarlight.statement.Options;
import io.nightworks.lunarlight.statement.Statements;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What {@code statement} answers its vectors. */
final class Bank {
    private Bank() {}

    static int all(Vectors vectors) {
        return vectors.answer("statement", "", Bank::answer);
    }

    private static @Nullable Object answer(Case one) {
        switch (one.text("op")) {
            case "detect":
                return Vectors.field("ok", Statements.detect(one.file()));
            case "options":
                return Vectors.field("ok", refused(one));
            case "read":
                return Vectors.told(() -> read(one).statements());
            case "check":
                return Vectors.told(() -> shown(read(one).checks()));
            default:
                throw new IllegalArgumentException("no such kind of case");
        }
    }

    private static List<Object> shown(List<Check> checks) {
        List<Object> all = new ArrayList<>();
        for (Check check : checks) {
            switch (check.outcome()) {
                case BALANCED:
                    all.add("balanced");
                    break;
                case UNCHECKED:
                    all.add(Vectors.field("unchecked", check.why()));
                    break;
                default:
                    Map<String, @Nullable Object> off =
                            Vectors.field("minor", check.difference());
                    off.put("currency", check.currency());
                    all.add(Vectors.field("unbalanced", Vectors.field("difference", off)));
            }
        }
        return all;
    }

    /** What the options of a case are refused with, or none. */
    private static @Nullable String refused(Case one) {
        Map<String, @Nullable Object> given = new LinkedHashMap<>(one.input);
        given.remove("op");
        try {
            Options.read(Json.write(given));
            return null;
        } catch (LunarlightException refusal) {
            if (!refusal.kind().equals(LunarlightException.REQUEST)) {
                throw refusal;
            }
            return refusal.getMessage();
        }
    }

    private static Statements read(Case one) {
        Options options = Options.of(Json.count(one.input.get("year")));
        Object limits = one.input.get("limits");
        if (limits != null) {
            Map<String, Long> given = new LinkedHashMap<>();
            Json.object(limits).forEach((name, limit) -> given.put(name, Json.whole(limit)));
            options = options.limits(given);
        }
        String format = Vectors.textOrNone(one.input.get("format"));
        if (format != null) {
            options = options.format(format);
        }
        Statements read = Statements.read(one.file(), options);
        if (format != null
                && !(format.equals(read.format())
                        && format.equals(Statements.detect(one.file())))) {
            throw new IllegalStateException("read as " + read.format() + ", not " + format);
        }
        return read;
    }
}
