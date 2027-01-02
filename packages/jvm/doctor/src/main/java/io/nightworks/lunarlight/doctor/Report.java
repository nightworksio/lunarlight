package io.nightworks.lunarlight.doctor;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.secret.Lent;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.UnaryOperator;
import org.jspecify.annotations.Nullable;

/** What a doctor found, made once and rendered as often as it is asked. */
public final class Report implements AutoCloseable {
    /** The most bytes a step's summary takes on a runner of GitHub's: 1 MiB. */
    public static final int STEP_SUMMARY = 1_048_576;

    private final Kept kept;

    private Report(Kept kept) {
        this.kept = kept;
    }

    /**
     * The report of the doctor {@code name}, of {@code checks}.
     *
     * @throws LunarlightException of kind {@code request} where what a check is said by is no
     *     message for a sentence it has
     */
    public static Report of(String name, List<Check> checks) {
        return of(name, checks, null);
    }

    /**
     * The same beside {@code extension}, the JSON text of an object of the application's own, which
     * the JSON and the SARIF renderings write as it is.
     *
     * @throws LunarlightException of kind {@code request} where it is not
     *     one JSON object with each key once, or what a check is said by is no message for a
     *     sentence it has
     */
    public static Report of(String name, List<Check> checks, @Nullable String extension) {
        Given.here(name, "name");
        Given.here(checks, "checks");
        Lent lent = new Lent();
        List<Object> all = new ArrayList<>();
        for (Check check : checks) {
            all.add(check.written(lent));
        }
        Map<String, Object> report = new LinkedHashMap<>();
        report.put("name", name);
        report.put("checks", all);
        if (extension != null) {
            report.put("extension", extension);
        }
        String written = Json.write(report);
        return new Report(
                PackageEngine.ENGINE.keep(
                        frame ->
                                frame.call("lunarlight_report_new")
                                        .text(written)
                                        .numbers(lent.handles(frame))
                                        .made("lunarlight_report_free")));
    }

    private Frame.Call call(Frame frame, String function) {
        return frame.call(function).handle(kept.in(frame));
    }

    private String rendered(String rendering, UnaryOperator<Frame.Call> given) {
        return PackageEngine.ENGINE.run(
                frame -> given.apply(call(frame, "lunarlight_report_" + rendering)).answered());
    }

    /** The worst of its checks', or {@link Status#SKIP} where none was asked. */
    public Status status() {
        return Word.read(
                Status.values(),
                PackageEngine.ENGINE.run(frame -> call(frame, "lunarlight_report_status").word()));
    }

    /**
     * What a process exits with that ends on it: {@code warn} on a warning, {@code fail} on a
     * failure, and 0 where it holds or was skipped.
     *
     * @throws LunarlightException of kind {@code request} where either is not from 0 to 255
     */
    public int exitCode(int warn, int fail) {
        if ((warn & 0xff) != warn || (fail & 0xff) != fail) {
            throw new LunarlightException(
                    LunarlightException.REQUEST, "an exit code is from 0 to 255");
        }
        return PackageEngine.ENGINE.run(
                frame ->
                        call(frame, "lunarlight_report_exit_code")
                                .number(warn)
                                .number(fail)
                                .small());
    }

    /** Lines for a person to read. */
    public String text() {
        return rendered("text", call -> call);
    }

    /** JSON, in the format of {@code schemas/doctor-report.schema.json}. */
    public String json() {
        return rendered("json", call -> call);
    }

    /** Annotations on a run of GitHub Actions. */
    public String github() {
        return rendered("github", call -> call);
    }

    /** Markdown within {@code within} bytes, {@link #STEP_SUMMARY} for a step's summary. */
    public String markdown(int within) {
        return rendered("markdown", call -> call.number(within));
    }

    /**
     * A SARIF 2.1.0 log.
     *
     * @param unplaced the file a finding that points at none is put at, or none
     * @param root the directory every file is written from, or none
     */
    public String sarif(@Nullable String unplaced, @Nullable String root) {
        return rendered("sarif", call -> call.optional(unplaced).optional(root));
    }

    /** GitLab's Code Quality, with a finding that points at no file put at {@code unplaced}. */
    public String codeQuality(@Nullable String unplaced) {
        return rendered("code_quality", call -> call.optional(unplaced));
    }

    /** The annotations of a check run, as JSON, with a finding of no file at {@code unplaced}. */
    public String annotations(@Nullable String unplaced) {
        return rendered("annotations", call -> call.optional(unplaced));
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }
}
