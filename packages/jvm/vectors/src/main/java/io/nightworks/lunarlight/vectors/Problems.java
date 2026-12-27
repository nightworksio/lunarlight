package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.problem.Declared;
import io.nightworks.lunarlight.problem.Documented;
import io.nightworks.lunarlight.problem.Problem;
import io.nightworks.lunarlight.problem.Remedy;
import io.nightworks.lunarlight.problem.Retry;
import io.nightworks.lunarlight.problem.Said;
import io.nightworks.lunarlight.problem.Severity;
import io.nightworks.lunarlight.problem.State;
import io.nightworks.lunarlight.problem.Step;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What {@code problem} answers its vectors. */
final class Problems {
    private Problems() {}

    static int all(Vectors vectors) {
        int ran = 0;
        // The package takes texts, and says no message.
        for (String kind : new String[] {"declared/", "document/", "folded/", "retry/"}) {
            ran += vectors.answer("problem", kind, one -> Vectors.told(() -> answer(one)));
        }
        return ran;
    }

    private static @Nullable Object answer(Case one) {
        switch (one.part(0)) {
            case "document":
                Documented documented = problem(Json.object(one.input.get("problem"))).document();
                Map<String, @Nullable Object> shown =
                        Vectors.field("document", Json.read(documented.document()));
                shown.put("text", documented.document());
                shown.put("exit", documented.exit());
                return shown;
            case "folded":
                return folded(
                        Json.each(
                                one.input.get("problems"), each -> problem(Json.object(each))));
            case "declared":
                return declared(one.input).explained();
            case "retry":
                return retried(one);
            default:
                throw new IllegalArgumentException("no such kind of case");
        }
    }

    private static List<Object> folded(List<Problem> problems) {
        List<Object> all = new ArrayList<>();
        for (Said said : Problem.folded(problems)) {
            Map<String, @Nullable Object> shown = Vectors.field("code", said.code());
            shown.put("what", said.what());
            shown.put("times", said.times());
            shown.put("said", said.often());
            all.add(shown);
        }
        return all;
    }

    private static Declared declared(Map<String, @Nullable Object> given) {
        Declared declared =
                Declared.of(
                        Json.text(given.get("code")),
                        Json.count(given.get("status")),
                        Json.text(given.get("title")),
                        Json.text(given.get("docs")));
        if (given.get("index") != null) {
            declared = declared.index(Json.text(given.get("index")));
        }
        if (given.get("severity") != null) {
            String severity = Json.text(given.get("severity")).toUpperCase(Locale.ROOT);
            declared = declared.severity(Severity.valueOf(severity));
        }
        if (given.get("exit") != null) {
            declared = declared.exit(Json.count(given.get("exit")));
        }
        if (given.get("means") != null) {
            declared = declared.means(Json.text(given.get("means")));
        }
        return declared;
    }

    private static Problem problem(Map<String, @Nullable Object> given) {
        Problem problem =
                Problem.of(
                        declared(Json.object(given.get("declared"))),
                        Json.text(given.get("what")),
                        Json.text(given.get("means")),
                        Json.text(given.get("todo")));
        if (given.get("detail") != null) {
            problem = problem.detail(Json.text(given.get("detail")));
        }
        if (given.get("retry_after_ms") != null) {
            problem = problem.retryAfter(millis(given, "retry_after_ms"));
        }
        if (given.get("cause") != null) {
            problem = problem.cause(problem(Json.object(given.get("cause"))));
        }
        if (given.get("state") != null) {
            problem = problem.state(Word.read(State.values(), given.get("state")));
        }
        if (given.get("todo_at") != null) {
            problem = problem.todoAt(Json.text(given.get("todo_at")));
        }
        for (Object remedy : listed(given, "remedies")) {
            problem = problem.remedy(remedy(Json.object(remedy)));
        }
        for (Object step : listed(given, "steps")) {
            problem = problem.step(step(Json.object(step)));
        }
        if (Vectors.holds(given.get("marking_detail"))) {
            problem = problem.markingDetail();
        }
        if (given.get("members") != null) {
            for (Object member : Json.list(given.get("members"))) {
                List<@Nullable Object> pair = Json.list(member);
                problem = problem.member(Json.text(pair.get(0)), Json.text(pair.get(1)));
            }
        }
        return problem;
    }

    private static List<@Nullable Object> listed(
            Map<String, @Nullable Object> given, String name) {
        Object listed = given.get(name);
        return listed == null ? new ArrayList<>() : Json.list(listed);
    }

    private static Remedy remedy(Map<String, @Nullable Object> given) {
        Remedy remedy = Remedy.of(Json.text(given.get("action")));
        String place = Vectors.textOrNone(given.get("place"));
        return place == null ? remedy : remedy.at(place);
    }

    private static Step step(Map<String, @Nullable Object> given) {
        Step step =
                Step.of(
                        Json.text(given.get("name")),
                        Word.read(Step.Came.values(), given.get("came")));
        String because = Vectors.textOrNone(given.get("because"));
        step = because == null ? step : step.because(because);
        return Vectors.holds(given.get("lasting")) ? step.lasting() : step;
    }

    private static Duration millis(Map<String, @Nullable Object> given, String name) {
        return Duration.ofMillis(Json.whole(given.get(name)));
    }

    private static Object retried(Case one) {
        Map<String, @Nullable Object> given = Json.object(one.input.get("retry"));
        Retry retry = Retry.times(Json.whole(given.get("attempts")));
        Object backoff = given.get("backoff");
        if (backoff != null) {
            Map<String, @Nullable Object> waits = Json.object(backoff);
            boolean jitter = Vectors.holds(waits.get("jitter"));
            retry = retry.waiting(millis(waits, "first_ms"), millis(waits, "longest_ms"), jitter);
        }
        Object draw = one.input.get("draw");
        Retry.Wait wait =
                retry.after(
                        Json.whole(one.input.get("attempt")),
                        draw == null ? null : Json.whole(draw));
        Duration before = wait.duration();
        Map<String, @Nullable Object> shown =
                Vectors.field("wait_ms", before == null ? null : before.toMillis());
        shown.put("said", wait.said());
        return shown;
    }
}
