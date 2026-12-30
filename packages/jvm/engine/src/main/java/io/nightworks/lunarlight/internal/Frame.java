package io.nightworks.lunarlight.internal;

import io.nightworks.lunarlight.LunarlightException;
import java.nio.charset.StandardCharsets;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import java.util.function.UnaryOperator;
import org.jspecify.annotations.Nullable;
import run.endive.runtime.Instance;
import run.endive.runtime.Memory;

/**
 * One operation of the engine: what it lends is written into buffers the engine hands out, which
 * are wiped and freed when it ends, whichever way it ends.
 */
public final class Frame {
    // How the engine lays out what it hands over, for a machine of 32 bits, as
    // bindings/c/layout.json writes it in words of a pointer's bytes: a test holds these to the
    // table, and the engine's build to its own layout.
    static final int POINTER_BYTES = 4;
    static final int STR_BYTES = 2 * POINTER_BYTES;
    static final int BUFFER_BYTES = 2 * POINTER_BYTES;
    static final int FAILURE_MESSAGE = STR_BYTES;
    static final int FAILURE_DETAIL = FAILURE_MESSAGE + BUFFER_BYTES;
    static final int FAILURE_SAID = FAILURE_DETAIL + BUFFER_BYTES;
    static final int FAILURE_BYTES = FAILURE_SAID + BUFFER_BYTES;

    // Where in the page of its own a call writes each answer, each after the one before it, so
    // that none grows into the next.
    private static final int BUFFER = 0;
    static final int FAILURE = BUFFER + BUFFER_BYTES;
    static final int HANDLE = FAILURE + FAILURE_BYTES;
    private static final int TASK = HANDLE + POINTER_BYTES;
    private static final int FLAG = TASK + POINTER_BYTES;
    private static final int COUNT = FLAG + POINTER_BYTES;
    private static final int WORD = COUNT + POINTER_BYTES;
    private static final int LIMIT = WORD + STR_BYTES;

    private static final int FAILED = 1;
    private static final int ASKS = 2;

    private final Engine engine;
    private final Instance instance;
    private final Memory memory;
    private final int scratch;
    private final List<Runnable> ends = new ArrayList<>();
    private @Nullable Error hosts;

    Frame(Engine engine, Instance instance, int scratch) {
        this.engine = engine;
        this.instance = instance;
        this.memory = instance.memory();
        this.scratch = scratch;
    }

    /** Whether {@code thrown} is what a host threw that was asked a question. */
    boolean isHosts(Error thrown) {
        return thrown == hosts;
    }

    /** The module's memory. */
    Memory memory() {
        return memory;
    }

    void end() {
        for (int place = ends.size() - 1; place >= 0 && engine.isCurrent(instance); place--) {
            ends.get(place).run();
        }
    }

    /**
     * Whether {@code handle} was lost with an engine that broke off, so what it was made of makes
     * it again.
     */
    public boolean lost(@Nullable Handle handle) {
        return handle == null || !handle.live(engine) && !handle.closed();
    }

    /** A call of the engine's function {@code name}, whose arguments are named in their order. */
    public Call call(String name) {
        return new Call(name);
    }

    /** What the engine is asked for a handle it frees when this operation ends. */
    public int owned(Call call, String free) {
        call.handle().run();
        return freed(free);
    }

    private int freed(String free) {
        int pointer = memory.readInt(scratch + HANDLE);
        ends.add(() -> engine.release(free, pointer));
        return pointer;
    }

    /** The same, with the word the engine answers beside the handle, which {@code word} is told. */
    public int ownedBeside(Call call, String free, Consumer<String> word) {
        call.handle().pointer(scratch + WORD).run();
        int pointer = freed(free);
        word.accept(call.kept());
        return pointer;
    }

    /** One call of the engine. */
    public final class Call {
        private final String name;
        private final List<Long> arguments = new ArrayList<>();

        private Call(String name) {
            this.name = name;
        }

        /** Lends {@code bytes}, as a pointer and a length: none where there are none. */
        public Call bytes(byte[] bytes) {
            arguments.add(unsigned(bytes.length == 0 ? 0 : lent(bytes)));
            arguments.add((long) bytes.length);
            return this;
        }

        /** Lends {@code text} in UTF-8. */
        public Call text(String text) {
            return bytes(text.getBytes(StandardCharsets.UTF_8));
        }

        /** Lends {@code text}, or none: one that is empty is there, and is not none. */
        public Call optional(@Nullable String text) {
            if (text == null) {
                return pointer(0).pointer(0);
            }
            if (text.isEmpty()) {
                return pointer(lent(new byte[1])).pointer(0);
            }
            return text(text);
        }

        /** Lends {@code value} as JSON. */
        public Call json(@Nullable Object value) {
            return text(Json.write(value));
        }

        /** Lends what the frame's own {@code owned} made for the operation. */
        public Call owned(int owned) {
            return pointer(owned);
        }

        /** Lends a handle. It refuses one that is closed, and one lost with an engine. */
        public Call handle(Handle handle) {
            if (!handle.live(engine)) {
                throw handle.closed()
                        ? new LunarlightException(
                                LunarlightException.REQUEST, "what is handed over is closed")
                        : new LunarlightException(
                                LunarlightException.FAULT,
                                "the engine that held what is handed over broke off");
            }
            // One that is let go of from here on is freed at the start of another operation, which
            // this one's lock keeps waiting.
            return pointer(handle.pointer());
        }

        /**
         * Lends handles as one list. The C ABI of WebAssembly passes a struct of two fields as the
         * address of a copy of it, which is what is lent.
         */
        public Call pointers(int[] pointers) {
            int list = pointers.length == 0 ? 0 : words(pointers);
            return pointer(words(list, pointers.length));
        }

        /** Lends numbers of 32 bits, as a pointer and a count. */
        public Call numbers(int[] numbers) {
            return pointer(numbers.length == 0 ? 0 : words(numbers)).pointer(numbers.length);
        }

        /** Hands a flag over. */
        public Call flag(boolean flag) {
            return number(flag ? 1 : 0);
        }

        /**
         * Hands a number of 32 bits over, or a size, neither of which is below nothing: the engine
         * would read one that is as a number of four billion.
         */
        public Call number(int number) {
            return pointer(natural(number));
        }

        /** Hands a whole number of 64 bits over. */
        public Call whole(long number) {
            arguments.add(number);
            return this;
        }

        /** Hands a number with a fraction over, such as the milliseconds of a moment. */
        public Call fraction(double number) {
            arguments.add(Double.doubleToRawLongBits(number));
            return this;
        }

        /** Hands an instant over, as the milliseconds since the Unix epoch. */
        public Call moment(Instant at) {
            return fraction(at.getEpochSecond() * 1000.0 + at.getNano() / 1000 / 1000.0);
        }

        /** Lends a size by its place, or none. */
        public Call limit(@Nullable Integer limit) {
            if (limit == null) {
                return pointer(0);
            }
            memory.writeI32(scratch + LIMIT, natural(limit));
            return pointer(scratch + LIMIT);
        }

        private Call pointer(int pointer) {
            arguments.add(unsigned(pointer));
            return this;
        }

        private Call handle() {
            return pointer(scratch + HANDLE);
        }

        /** Runs it, for the text it answers. */
        public String answered() {
            String text = answeredOrNone();
            if (text == null) {
                throw Json.unread();
            }
            return text;
        }

        /** Runs it, for the text it answers or none. */
        public @Nullable String answeredOrNone() {
            byte[] answer = answeredBytes();
            return answer == null ? null : new String(answer, StandardCharsets.UTF_8);
        }

        /** Runs it, for the bytes it answers or none. */
        public byte @Nullable [] answeredBytes() {
            pointer(scratch + BUFFER).run();
            return taken(scratch + BUFFER);
        }

        /** Runs it, where it answers nothing. */
        public void done() {
            run();
        }

        /** Runs it, for the flag it answers. */
        public boolean holds() {
            return small() != 0;
        }

        /** Runs it, for the number of eight bits it answers. */
        public int small() {
            pointer(scratch + FLAG).run();
            return Byte.toUnsignedInt(memory.read(scratch + FLAG));
        }

        /** Runs it, for the count it answers. */
        public int counted() {
            pointer(scratch + COUNT).run();
            return memory.readInt(scratch + COUNT);
        }

        /** Runs it, for the count it answers beside a flag, or none where the flag is not set. */
        public @Nullable Integer countedWhere() {
            pointer(scratch + FLAG).pointer(scratch + COUNT).run();
            return memory.read(scratch + FLAG) == 0 ? null : memory.readInt(scratch + COUNT);
        }

        /** Runs it, for the word it answers, which the engine keeps. */
        public String word() {
            pointer(scratch + WORD).run();
            return kept();
        }

        private String kept() {
            return utf8(copied(scratch + WORD));
        }

        /**
         * Runs it, for the text it answers once {@code host} has answered each question it asks.
         *
         * <p>The engine is let go of while the host answers, so another thread may call it, and so
         * may the host. What the host throws gives the operation up.
         */
        public String asking(UnaryOperator<String> host) {
            int status = pointer(scratch + BUFFER).pointer(scratch + TASK).run();
            while (status == ASKS) {
                status = asked(memory.readInt(scratch + TASK), host);
            }
            byte[] answer = taken(scratch + BUFFER);
            if (answer == null) {
                throw Json.unread();
            }
            return new String(answer, StandardCharsets.UTF_8);
        }

        private int asked(int task, UnaryOperator<String> host) {
            // A task is freed by its answer, and otherwise here.
            boolean answered = false;
            try {
                String question = call("lunarlight_task_question").pointer(task).word();
                String answer;
                try {
                    answer = engine.unlocked(() -> host.apply(question));
                } catch (Error theirs) {
                    hosts = theirs;
                    throw theirs;
                }
                if (!engine.isCurrent(instance)) {
                    throw new LunarlightException(
                            LunarlightException.FAULT,
                            "the engine broke off while its host answered");
                }
                Call next = call("lunarlight_task_answer").pointer(task).text(answer);
                answered = true;
                return next.pointer(scratch + BUFFER).pointer(scratch + TASK).run();
            } finally {
                if (!answered && engine.isCurrent(instance)) {
                    engine.release("lunarlight_task_free", unsigned(task));
                }
            }
        }

        /** Runs it, for the JSON it answers. */
        public @Nullable Object read() {
            return Json.read(answered());
        }

        /** Runs it, for the handle it answers, which {@code free} frees. */
        public Handle made(String free) {
            Handle made = madeOrNone(free);
            if (made == null) {
                throw Json.unread();
            }
            return made;
        }

        /** Runs it, for the handle it answers or none. */
        public @Nullable Handle madeOrNone(String free) {
            handle().run();
            return wrote(free);
        }

        /** Runs it, for the handle it answers and a word beside it, which {@code word} is told. */
        public Handle madeBeside(String free, Consumer<String> word) {
            handle().pointer(scratch + WORD).run();
            word.accept(kept());
            Handle made = wrote(free);
            if (made == null) {
                throw Json.unread();
            }
            return made;
        }

        private @Nullable Handle wrote(String free) {
            int pointer = memory.readInt(scratch + HANDLE);
            return pointer == 0 ? null : new Handle(engine, pointer, free);
        }

        private int run() {
            pointer(scratch + FAILURE);
            long[] given = new long[arguments.size()];
            for (int place = 0; place < given.length; place++) {
                given[place] = arguments.get(place);
            }
            int status = (int) engine.invoke(name, given);
            if (status == FAILED) {
                throw failure();
            }
            return status;
        }

        /** A copy of the buffer the engine wrote at {@code at}, which is freed. */
        private byte @Nullable [] taken(int at) {
            byte[] copied = copied(at);
            if (copied != null) {
                engine.release(
                        "lunarlight_buffer_free",
                        unsigned(memory.readInt(at)),
                        unsigned(memory.readInt(at + POINTER_BYTES)));
            }
            return copied;
        }

        /** The words of {@code numbers}, lent where a number of four bytes may start. */
        private int words(int... numbers) {
            // The engine hands a buffer out at any byte, so the first that four divides is taken.
            int room = lent(new byte[numbers.length * POINTER_BYTES + POINTER_BYTES - 1]);
            int start = (room + POINTER_BYTES - 1) & -POINTER_BYTES;
            for (int place = 0; place < numbers.length; place++) {
                memory.writeI32(start + place * POINTER_BYTES, numbers[place]);
            }
            return start;
        }

        /** Where {@code bytes} are, in a buffer the engine hands out and wipes as the frame ends. */
        private int lent(byte[] bytes) {
            int length = bytes.length;
            if (length > engine.room()) {
                throw new LunarlightException(
                        LunarlightException.FAULT,
                        "what is handed over does not fit the engine's memory, of at most "
                                + engine.ceilingMiB()
                                + " MiB");
            }
            long status =
                    engine.invoke(
                            "lunarlight_buffer_new",
                            length,
                            unsigned(scratch + BUFFER),
                            unsigned(scratch + FAILURE));
            if ((int) status == FAILED) {
                throw failure();
            }
            int pointer = memory.readInt(scratch + BUFFER);
            ends.add(() -> engine.release("lunarlight_buffer_free", unsigned(pointer), length));
            memory.write(pointer, bytes, 0, length);
            return pointer;
        }

        private LunarlightException failure() {
            int at = scratch + FAILURE;
            byte[] kind = copied(at);
            byte[] message = copied(at + FAILURE_MESSAGE);
            byte[] detail = copied(at + FAILURE_DETAIL);
            byte[] written = copied(at + FAILURE_SAID);
            engine.release("lunarlight_failure_free", unsigned(at));
            Map<String, Object> told =
                    detail == null || detail.length == 0
                            ? Collections.emptyMap()
                            : present(Json.object(Json.read(utf8(detail))));
            @Nullable Map<String, @Nullable Object> said =
                    written == null || written.length == 0
                            ? null
                            : Json.object(Json.read(utf8(written)));
            return new LunarlightException(utf8(kind), utf8(message), told, said);
        }

        /** A copy of what the pointer and the length at {@code at} are of. */
        private byte @Nullable [] copied(int at) {
            int pointer = memory.readInt(at);
            int length = memory.readInt(at + POINTER_BYTES);
            return pointer == 0 ? null : memory.readBytes(pointer, length);
        }
    }

    /** The members of {@code said} that are something. */
    private static Map<String, Object> present(Map<String, @Nullable Object> said) {
        Map<String, Object> present = new LinkedHashMap<>();
        for (Map.Entry<String, @Nullable Object> member : said.entrySet()) {
            Object value = member.getValue();
            if (value != null) {
                present.put(member.getKey(), value);
            }
        }
        return present;
    }

    private static String utf8(byte @Nullable [] bytes) {
        return bytes == null ? "" : new String(bytes, StandardCharsets.UTF_8);
    }

    private static int natural(int number) {
        if (number < 0) {
            throw new LunarlightException(
                    LunarlightException.REQUEST, "a number is below nothing: " + number);
        }
        return number;
    }

    private static long unsigned(int pointer) {
        return Integer.toUnsignedLong(pointer);
    }
}
