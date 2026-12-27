package io.nightworks.lunarlight.internal;

import java.util.function.Consumer;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * Something the engine holds that is made of what this package holds too, such as a time zone and
 * its file. So it outlives an engine that broke off: the next operation makes it again.
 */
public final class Kept implements AutoCloseable {
    private final Consumer<Function<Frame, @Nullable Object>> engine;
    private final Function<Frame, Handle> makes;

    // Read and written while the engine runs an operation, which one does at a time.
    private @Nullable Handle handle;

    /** What {@code makes} makes, at once, so what cannot be made is refused here. */
    Kept(Consumer<Function<Frame, @Nullable Object>> engine, Function<Frame, Handle> makes) {
        this.engine = engine;
        this.makes = makes;
        engine.accept(this::in);
    }

    /**
     * {@code handle}, which nothing makes again: once an engine that broke off lost it, every call
     * is refused as a {@code fault}.
     */
    Kept(Consumer<Function<Frame, @Nullable Object>> engine, Handle handle) {
        this.engine = engine;
        this.makes = frame -> handle;
        this.handle = handle;
    }

    /** Its handle, for a call of {@code frame}. */
    public Handle in(Frame frame) {
        Handle made = handle;
        if (made == null || frame.lost(made)) {
            made = makes.apply(frame);
            handle = made;
        }
        return made;
    }

    /**
     * Frees it. One that is closed is refused by every call from then on. One that an engine lost
     * is not made again to be freed: what it is made of may be closed by now, or be a secret.
     */
    @Override
    public void close() {
        engine.accept(
                frame -> {
                    Handle made = handle;
                    if (made != null) {
                        made.close();
                    }
                    return null;
                });
    }
}
