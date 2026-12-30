package io.nightworks.lunarlight.internal;

import io.nightworks.lunarlight.LunarlightException;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.locks.ReentrantLock;
import java.util.function.Function;
import java.util.function.IntSupplier;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;
import run.endive.runtime.ExportFunction;
import run.endive.runtime.Instance;
import run.endive.runtime.Memory;

/**
 * An engine: the C ABI of the Rust crates, built as a WebAssembly module that imports nothing and
 * compiled to the bytecode of a jar when the jar is built, so nothing native is loaded and nothing
 * is compiled as it runs. There are two, which carry other components: {@code PhoneEngine} and
 * {@code FullEngine}, one of each in a process. A package calls one through its {@link Component},
 * which holds the engine to the package's version.
 *
 * <p>One instance runs one call at a time. Any number of threads may call a component: each call
 * holds the engine's lock from its first argument to its last answer, so two calls never meet in
 * the module's memory, and neither waits on anything but the other's work.
 */
public final class Engine {
    /** What a fault says: that the engine broke off, and nothing of what it was asked. */
    private static final String FAULT_SAID =
            "the engine broke off, and nothing of what it was asked is said";

    private static final String FULL_SAID =
            "the process has no room for what the engine was asked";

    /**
     * The most memory an instance is let keep, in pages of 64 KiB: 256 MiB, as in Go, so one large
     * untrusted input cannot leave the process holding what it grew to. An input longer than what it
     * leaves above the memory an instance starts with is a fault, and an instance past it is ended
     * after its call where no handle made in it is still reached, so the next call starts afresh.
     */
    static final int MEMORY_PAGES = 4096;

    private final ReentrantLock lock = new ReentrantLock();
    private final Supplier<Instance> starts;
    private final IntSupplier level;
    private final int ceiling;

    /** What it made and has not freed. */
    final Handles handles = new Handles(this);

    // Each is read and written with the lock held.
    private @Nullable Instance current;
    private int scratch;
    private final Map<String, ExportFunction> functions = new HashMap<>();
    // What the module carries, each component with its version: the same in every instance of it,
    // so it is asked once.
    private @Nullable Map<String, String> carried;
    // The pages the instance there is started with, its page for answers included.
    private int startedWith;

    /** The engine that {@code starts} starts an instance of. */
    public Engine(Supplier<Instance> starts) {
        this(starts, () -> Platform.level(Platform.ANDROID));
    }

    /** The same, on the level of Android {@code level} says. */
    Engine(Supplier<Instance> starts, IntSupplier level) {
        this(starts, level, MEMORY_PAGES);
    }

    /** The same, keeping at most {@code ceiling} pages of memory, which a test lowers. */
    Engine(Supplier<Instance> starts, IntSupplier level, int ceiling) {
        this.starts = starts;
        this.level = level;
        this.ceiling = ceiling;
    }

    /** An engine of the same module that keeps at most {@code pages} pages, for a test. */
    Engine within(int pages) {
        return new Engine(starts, level, pages);
    }

    /**
     * The most bytes one input may be: what the ceiling leaves above the memory the instance there
     * is started with. The lock is held.
     */
    long room() {
        return ((long) ceiling - startedWith) * Memory.PAGE_SIZE;
    }

    /** The ceiling, in MiB, as a fault names it. */
    long ceilingMiB() {
        return ((long) ceiling * Memory.PAGE_SIZE) >> 20;
    }

    /**
     * The component {@code name} of this engine, for a package at {@code version}: each of its
     * operations is refused where the engine does not carry it at that version.
     */
    public Component component(String name, String version) {
        return new Component(this, name, version);
    }

    /**
     * Runs {@code work} as one operation, and frees what it lent.
     *
     * <p>One the process has no room for is a {@code fault}, so a document that is too large costs
     * its own answer and not the application. The engine ends with it, since its memory grew to
     * what there was and gives nothing back while it lasts.
     */
    <T extends @Nullable Object> T run(Function<Frame, T> work) {
        return locked(
                () -> {
                    @Nullable Frame frame = null;
                    try {
                        handles.drain();
                        Instance instance = started();
                        frame = new Frame(this, instance, scratch);
                        try {
                            return work.apply(frame);
                        } finally {
                            frame.end();
                            shrunk();
                        }
                    } catch (OutOfMemoryError full) {
                        if (frame != null && frame.isHosts(full)) {
                            throw full;
                        }
                        breakOff();
                    }
                    throw new LunarlightException(LunarlightException.FAULT, FULL_SAID);
                });
    }

    /**
     * Ends the instance there is where its memory grew past the ceiling and nothing made in it is
     * still reached, so the memory it grew to is let go of: Endive's memory never shrinks.
     */
    private void shrunk() {
        Instance instance = current;
        if (instance != null && instance.memory().pages() > ceiling && handles.count() == 0) {
            breakOff();
        }
    }

    /** Ends the instance there is: what it held is lost, and the next call starts another. */
    private void breakOff() {
        Instance instance = current;
        if (instance == null) {
            return;
        }
        current = null;
        functions.clear();
        handles.lose();
        // What was lent and is not freed may hold a credential.
        Memory memory = instance.memory();
        memory.fill((byte) 0, 0, memory.pages() * Memory.PAGE_SIZE);
    }

    <T extends @Nullable Object> T locked(Supplier<T> work) {
        lock.lock();
        try {
            return work.get();
        } finally {
            lock.unlock();
        }
    }

    /** Runs {@code work} with the engine let go of, which this thread holds, once. */
    <T extends @Nullable Object> T unlocked(Supplier<T> work) {
        lock.unlock();
        try {
            return work.get();
        } finally {
            lock.lock();
        }
    }

    private Instance started() {
        Instance running = current;
        if (running != null) {
            return running;
        }
        Platform.held(level.getAsInt());
        Instance made;
        try {
            made = starts.get();
        } catch (RuntimeException broken) {
            throw new LunarlightException(LunarlightException.FAULT, "the engine does not start");
        }
        // A page of the module's memory that its allocator never hands out, for what a call writes
        // its answers to.
        int page = made.memory().grow(1);
        if (page < 0) {
            throw new LunarlightException(
                    LunarlightException.FAULT, "the engine's memory cannot grow by a page");
        }
        scratch = page * Memory.PAGE_SIZE;
        startedWith = made.memory().pages();
        current = made;
        if (carried == null) {
            carried = versions(made);
        }
        return made;
    }

    /**
     * What {@code made} carries, each component with its version, as {@code lunarlight_versions}
     * answers. One that cannot tell breaks off as any call does, so the next asks again.
     */
    private Map<String, String> versions(Instance made) {
        // It lends nothing, so the frame has nothing to free as it ends.
        Frame frame = new Frame(this, made, scratch);
        Map<String, String> read = new HashMap<>();
        for (Map.Entry<String, @Nullable Object> each :
                Json.object(frame.call("lunarlight_versions").read()).entrySet()) {
            read.put(each.getKey(), Json.text(each.getValue()));
        }
        return read;
    }

    /**
     * Refuses as a {@code fault} an engine that does not carry {@code name} at {@code version}: a
     * package writes what the engine of its own version reads, and Gradle may hand it another's.
     */
    void carries(String name, String version) {
        Map<String, String> read = carried;
        @Nullable String found = read == null ? null : read.get(name);
        if (found == null) {
            throw new LunarlightException(
                    LunarlightException.FAULT, "the engine is built without " + name);
        }
        if (!found.equals(version)) {
            throw new LunarlightException(
                    LunarlightException.FAULT,
                    "the engine carries " + name + " " + found + ", and this package is " + version);
        }
    }

    boolean isCurrent(Instance instance) {
        return instance == current;
    }

    /** Calls a function that frees, and answers nothing. */
    void release(String name, long... arguments) {
        try {
            invoke(name, arguments);
        } catch (LunarlightException broken) {
            // The instance is gone, and what was to be freed with it.
        }
    }

    /**
     * Calls the module's function {@code name}. One that does not return ends the instance, since
     * what it holds may be half changed: the next call starts another. A name the module lacks
     * changes nothing in it, so it is a fault that ends nothing.
     */
    long invoke(String name, long... arguments) {
        Instance instance = current;
        if (instance == null) {
            throw new LunarlightException(LunarlightException.FAULT, FAULT_SAID);
        }
        ExportFunction function;
        try {
            function = functions.computeIfAbsent(name, instance::export);
        } catch (RuntimeException missing) {
            throw new LunarlightException(LunarlightException.FAULT, FAULT_SAID);
        }
        boolean returned = false;
        try {
            long[] answered = function.apply(arguments);
            returned = true;
            return answered == null || answered.length == 0 ? 0 : answered[0];
        } catch (RuntimeException | StackOverflowError broken) {
            // Not as its cause: what a host logs of this is the fault's own words.
            throw new LunarlightException(LunarlightException.FAULT, FAULT_SAID);
        } finally {
            if (!returned) {
                breakOff();
            }
        }
    }
}
