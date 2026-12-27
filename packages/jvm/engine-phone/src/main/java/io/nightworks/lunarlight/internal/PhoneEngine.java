package io.nightworks.lunarlight.internal;

import java.util.function.Function;
import org.jspecify.annotations.Nullable;
import run.endive.runtime.Instance;

/** The engine that carries what a phone is handed: playlists, byte ranges and schedules. */
public final class PhoneEngine {
    static final Engine ENGINE =
            new Engine(
                    () ->
                            Instance.builder(PhoneModule.load())
                                    .withMachineFactory(PhoneModule::create)
                                    .build());

    private PhoneEngine() {}

    /** Runs {@code work} as one operation, and frees what it lent. */
    public static <T extends @Nullable Object> T run(Function<Frame, T> work) {
        return ENGINE.run(work);
    }

    /** What {@code makes} makes, kept in this engine. */
    public static Kept keep(Function<Frame, Handle> makes) {
        return new Kept(ENGINE::run, makes);
    }
}
