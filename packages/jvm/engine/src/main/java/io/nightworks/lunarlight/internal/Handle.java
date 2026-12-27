package io.nightworks.lunarlight.internal;

import java.lang.ref.PhantomReference;

/**
 * What an engine made and holds in its memory, such as a time zone.
 *
 * <p>It is freed by {@link #close()}, or once nothing refers to it: the engine is asked to free
 * what was let go of at the start of its next call, on the thread of that call, since the module
 * runs one call at a time. {@code java.lang.ref.Cleaner} would start a thread, and is not on every
 * Android the kit runs on.
 */
public final class Handle implements AutoCloseable {
    private final Engine engine;
    private final Held held;

    Handle(Engine engine, int pointer, String free) {
        this.engine = engine;
        held = new Held(this, engine.handles, pointer, free);
        engine.handles.add(held);
    }

    /** The pointer, in the instance that made it. */
    int pointer() {
        return held.pointer;
    }

    /** Whether the instance of {@code by} that runs made it, and it is not freed. */
    boolean live(Engine by) {
        return engine == by && by.handles.holds(held);
    }

    /** Whether it was closed, and not lost with an engine that broke off. */
    boolean closed() {
        return held.closed;
    }

    /** Frees it now. A second time does nothing. */
    @Override
    public void close() {
        engine.locked(
                () -> {
                    held.closed = true;
                    engine.handles.free(held);
                    return null;
                });
    }

    /** What is left of a handle that is gone: where it was, and how it is freed. */
    static final class Held extends PhantomReference<Handle> {
        final int pointer;
        final String free;
        private boolean closed;

        private Held(Handle handle, Handles among, int pointer, String free) {
            super(handle, among.letGo);
            this.pointer = pointer;
            this.free = free;
        }
    }
}
