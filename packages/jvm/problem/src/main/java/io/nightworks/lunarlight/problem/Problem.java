package io.nightworks.lunarlight.problem;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

/** A problem: its code, what happened, what it means and what to do. Each setter answers a copy. */
public final class Problem {
    private static final String DECLARED = "declared";

    private final Map<String, Object> written;

    private Problem(Map<String, Object> written) {
        this.written = written;
    }

    /** The problem of the code {@code declared}. */
    public static Problem of(Declared declared, String what, String means, String todo) {
        Given.here(declared, DECLARED);
        Given.here(what, "what");
        Given.here(means, "means");
        Given.here(todo, "todo");
        Map<String, Object> written = new LinkedHashMap<>();
        written.put(DECLARED, declared.written());
        written.put("what", what);
        written.put("means", means);
        written.put("todo", todo);
        return new Problem(written);
    }

    private Problem with(String name, Object value) {
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put(name, value);
        return new Problem(changed);
    }

    /** With what whoever runs the service is told, which no document holds. */
    public Problem detail(String detail) {
        Given.here(detail, "detail");
        return with("detail", detail);
    }

    /** With how long to wait before it is worth trying again. */
    public Problem retryAfter(Duration wait) {
        Given.here(wait, "wait");
        return with("retry_after_ms", Math.max(wait.toMillis(), 0));
    }

    /** With the problem that caused it. */
    public Problem cause(Problem cause) {
        Given.here(cause, "cause");
        return with("cause", cause.written);
    }

    /** With where it stands: {@link State#ACTIONABLE} unless it says otherwise. */
    public Problem state(State state) {
        Given.here(state, "state");
        return with("state", Word.of(state));
    }

    /** With where what there is to do is done. Its document withholds any credential in it. */
    public Problem todoAt(String place) {
        Given.here(place, "place");
        return with("todo_at", place);
    }

    /** With something else to do, after those before it: the most likely first. */
    public Problem remedy(Remedy remedy) {
        Given.here(remedy, "remedy");
        return after("remedies", remedy.written());
    }

    /** With a step of the work it ended part-way, after those before it. */
    public Problem step(Step step) {
        Given.here(step, "step");
        return after("steps", step.written());
    }

    /** With its document saying that it has a detail, and not what, where it has one. */
    public Problem markingDetail() {
        return with("marking_detail", true);
    }

    /**
     * With a member of its document beside its own, after those before it. {@code json} is the text
     * of one JSON value, which is written as it is.
     */
    public Problem member(String name, String json) {
        Given.here(name, "name");
        Given.here(json, "json");
        return after("members", Arrays.asList(name, json));
    }

    /** With {@code item} at the end of the list {@code name}. */
    private Problem after(String name, Object item) {
        List<Object> items = new ArrayList<>();
        Object before = written.get(name);
        if (before != null) {
            items.addAll(Json.list(before));
        }
        items.add(item);
        return with(name, items);
    }

    /**
     * Its document, and what a process that ends on it exits with.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where its code
     *     does not explain itself or names no index, and of kind {@code name}, {@code reserved},
     *     {@code repeated}, {@code too_many}, {@code too_long}, {@code too_deep} or {@code json}
     *     where a member is not one a document takes
     */
    public Documented document() {
        Map<String, String> answer =
                Json.members(
                        FullEngine.run(
                                frame ->
                                        frame.call("lunarlight_problem_document")
                                                .json(written)
                                                .answered()),
                        "document",
                        "exit");
        return new Documented(
                String.valueOf(answer.get("document")),
                Json.count(Json.read(String.valueOf(answer.get("exit")))));
    }

    /**
     * Each of {@code problems} said once, in the order they first came. Two are the same where
     * their code and what happened are.
     */
    public static List<Said> folded(List<Problem> problems) {
        Given.here(problems, "problems");
        List<Object> all =
                problems.stream().map(problem -> problem.written).collect(Collectors.toList());
        Object said =
                FullEngine.run(frame -> frame.call("lunarlight_problem_folded").json(all).read());
        return Json.each(said, one -> new Said(Answer.of(one)));
    }

    /** Its code and what happened. */
    @Override
    public String toString() {
        return Json.object(written.get(DECLARED)).get("code") + ": " + written.get("what");
    }
}
