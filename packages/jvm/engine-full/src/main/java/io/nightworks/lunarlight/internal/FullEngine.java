package io.nightworks.lunarlight.internal;

import java.util.function.Function;
import org.jspecify.annotations.Nullable;
import run.endive.runtime.Instance;

/** The engine that carries every other component there is a package of. */
public final class FullEngine {
    static final Engine ENGINE =
            new Engine(
                    () ->
                            Instance.builder(FullModule.load())
                                    .withMachineFactory(FullModule::create)
                                    .build());

    private FullEngine() {}

    /** Runs {@code work} as one operation, and frees what it lent. */
    public static <T extends @Nullable Object> T run(Function<Frame, T> work) {
        return ENGINE.run(work);
    }

    /** What {@code makes} makes, kept in this engine. */
    public static Kept keep(Function<Frame, Handle> makes) {
        return new Kept(ENGINE::run, makes);
    }

    /** {@code handle} kept as it is, for what this package holds nothing of to make again. */
    public static Kept held(Handle handle) {
        return new Kept(ENGINE::run, handle);
    }
}
