package io.nightworks.lunarlight.vectors;

import java.io.File;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Function;

/**
 * Answers every vector with no test framework, for an Android device: {@code jvm.sh android} runs
 * it there with {@code app_process}, over the same classes an application takes.
 */
public final class Device {
    private static final Map<String, Function<Vectors, Integer>> COMPONENTS =
            new LinkedHashMap<>();

    static {
        COMPONENTS.put("hls", Answers::hls);
        COMPONENTS.put("http", Answers::http);
        COMPONENTS.put("schedule", Answers::schedule);
        COMPONENTS.put("secret", Secrets::all);
        COMPONENTS.put("headers", Secrets::headers);
        COMPONENTS.put("problem", Problems::all);
        COMPONENTS.put("doctor", Doctors::all);
        COMPONENTS.put("statement", Bank::all);
        COMPONENTS.put("locale", Languages::all);
        COMPONENTS.put("cloudevents", Events::all);
        COMPONENTS.put("egress", Outside::all);
        COMPONENTS.put("redact", Redactions::all);
        COMPONENTS.put("openid", Tokens::all);
        COMPONENTS.put("webhook", Webhooks::all);
        COMPONENTS.put("messageformat", Messages::all);
        COMPONENTS.put("cassette", Recordings::all);
        COMPONENTS.put("trace", Traces::all);
    }

    /** Those of a million values, whose trees the runner holds beside the engine. */
    private static final String MILLION = "redact/size/";

    private Device() {}

    /**
     * Answers the vectors below the directory it is given, so many rounds of them as it is told,
     * and says how many. A runtime compiles what it has run for a while, and one that compiles it
     * wrong answers the first round right.
     *
     * <p>Those of a million values are asked apart, with {@code large-heap} after the rounds, of a
     * process that has the heap for them.
     */
    public static void main(String[] arguments) {
        boolean large = arguments.length > 2 && arguments[2].equals("large-heap");
        Vectors vectors =
                new Vectors(new File(arguments[0]), name -> name.startsWith(MILLION) == large);
        int rounds = Integer.parseInt(arguments[1]);
        long started = System.nanoTime();
        int ran = 0;
        boolean all = true;
        for (int round = 1; round <= rounds; round++) {
            for (Map.Entry<String, Function<Vectors, Integer>> component : COMPONENTS.entrySet()) {
                String asked = "round " + round + ", " + component.getKey() + ": ";
                long from = System.nanoTime();
                try {
                    int each = component.getValue().apply(vectors);
                    if (each > 0) {
                        System.out.println(
                                asked + each + " in " + since(from) + " ms, " + vectors.slowest());
                    }
                    ran += each;
                } catch (AssertionError | LinkageError wrong) {
                    // A method the device has not is a finding, and the others are asked all the
                    // same.
                    System.out.println(
                            asked + (wrong instanceof LinkageError ? wrong : wrong.getMessage()));
                    all = false;
                }
            }
        }
        long took = since(started);
        if (all && ran > 0) {
            String heap =
                    large ? "of a million values, with a large heap," : "with an ordinary heap";
            System.out.println("answered " + ran + " vectors " + heap + " in " + took + " ms");
        }
    }

    private static long since(long nanos) {
        return (System.nanoTime() - nanos) / 1_000_000;
    }
}
