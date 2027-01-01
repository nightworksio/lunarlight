package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.doctor.Check;
import io.nightworks.lunarlight.doctor.Report;
import io.nightworks.lunarlight.doctor.Status;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What {@code doctor} answers its vectors. */
final class Doctors {
    private Doctors() {}

    static int all(Vectors vectors) {
        return vectors.answer("doctor", "", one -> Vectors.field("ok", rendered(one)));
    }

    private static Object rendered(Case one) {
        List<Check> checks =
                Json.each(one.input.get("checks"), check -> check(Json.object(check)));
        String unplaced = Vectors.textOrNone(one.input.get("unplaced"));
        String root = Vectors.textOrNone(one.input.get("root"));
        Object within = one.input.get("within");
        int most = within == null ? Report.STEP_SUMMARY : Json.count(within);
        String extension = Vectors.textOrNone(one.input.get("extension"));
        try (Report report = Report.of(one.text("name"), checks, extension)) {
            Map<String, @Nullable Object> shown = Vectors.field("text", report.text());
            shown.put("json", report.json());
            shown.put("github", report.github());
            shown.put("markdown", report.markdown(most));
            shown.put("sarif", report.sarif(unplaced, root));
            shown.put("code_quality", report.codeQuality(unplaced));
            shown.put("annotations", report.annotations(unplaced));
            return shown;
        }
    }

    private static Check check(Map<String, @Nullable Object> given) {
        Check check =
                Check.of(
                        Json.text(given.get("id")),
                        Json.text(given.get("title")),
                        Status.valueOf(Json.text(given.get("status")).toUpperCase(Locale.ROOT)),
                        Json.text(given.get("what")));
        if (given.get("means") != null) {
            check = check.means(Json.text(given.get("means")));
        }
        if (given.get("todo") != null) {
            check = check.todo(Json.text(given.get("todo")));
        }
        if (given.get("said") != null) {
            check = check.said(Json.text(given.get("said")));
        }
        if (given.get("location") != null) {
            Map<String, @Nullable Object> at = Json.object(given.get("location"));
            check = check.at(Json.text(at.get("file")), place(at, "line"), place(at, "column"));
        }
        if (given.get("evidence") != null) {
            for (Object item : Json.list(given.get("evidence"))) {
                Map<String, @Nullable Object> evidence = Json.object(item);
                String name = Json.text(evidence.get("name"));
                check = check.evidence(name, value(evidence.get("value")));
            }
        }
        return check;
    }

    private static long place(Map<String, @Nullable Object> at, String name) {
        Object place = at.get(name);
        return place == null ? 0 : Json.whole(place);
    }

    /** A text a vector writes plain, or as pieces of which some are secret. */
    private static @Nullable SecretText value(@Nullable Object written) {
        if (!(written instanceof List)) {
            return written == null ? null : SecretText.of(Json.text(written));
        }
        SecretText text = SecretText.of("");
        for (Object item : Json.list(written)) {
            Map<String, @Nullable Object> piece = Json.object(item);
            if (piece.get("plain") != null) {
                text = text.and(Json.text(piece.get("plain")));
            } else {
                Secret secret = Secret.of(Json.text(piece.get("secret")));
                Object name = piece.get("name");
                text = text.and(name == null ? secret : secret.withName(Json.text(name)));
            }
        }
        return text;
    }
}
