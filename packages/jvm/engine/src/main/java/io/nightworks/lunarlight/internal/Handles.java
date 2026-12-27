package io.nightworks.lunarlight.internal;

import java.lang.ref.ReferenceQueue;
import java.util.HashSet;
import java.util.Set;

/** What an engine made and has not freed. Whoever reads or changes it holds the engine's lock. */
final class Handles {
    private final Engine engine;
    final ReferenceQueue<Handle> letGo = new ReferenceQueue<>();
    private final Set<Handle.Held> held = new HashSet<>();

    Handles(Engine engine) {
        this.engine = engine;
    }

    void add(Handle.Held made) {
        held.add(made);
    }

    boolean holds(Handle.Held made) {
        return held.contains(made);
    }

    int count() {
        return held.size();
    }

    /** Frees {@code made}, once. */
    void free(Handle.Held made) {
        if (held.remove(made)) {
            engine.release(made.free, Integer.toUnsignedLong(made.pointer));
        }
    }

    /** Frees everything nothing refers to any longer. */
    void drain() {
        for (Object let = letGo.poll(); let != null; let = letGo.poll()) {
            free((Handle.Held) let);
        }
    }

    /** Lets go of everything, as an engine that breaks off does. */
    void lose() {
        held.clear();
    }
}
