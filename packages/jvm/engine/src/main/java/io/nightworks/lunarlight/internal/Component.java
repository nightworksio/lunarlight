package io.nightworks.lunarlight.internal;

import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * A component of an engine, as the package of it calls it. Each operation is refused as a {@code
 * fault} where the engine does not carry the component at the package's version: the package writes
 * what the engine of its own version reads, and a build may hand it another engine.
 */
public final class Component {
    /** The engine it is of. */
    final Engine engine;

    private final String name;
    private final String version;

    Component(Engine engine, String name, String version) {
        this.engine = engine;
        this.name = name;
        this.version = version;
    }

    /** Runs {@code work} as one operation, and frees what it lent. */
    public <T extends @Nullable Object> T run(Function<Frame, T> work) {
        return engine.run(
                frame -> {
                    engine.carries(name, version);
                    return work.apply(frame);
                });
    }

    /** What {@code makes} makes, kept in the engine. */
    public Kept keep(Function<Frame, Handle> makes) {
        return new Kept(this::run, makes);
    }

    /** {@code handle} kept as it is, for what the package holds nothing of to make again. */
    public Kept held(Handle handle) {
        return new Kept(this::run, handle);
    }
}
