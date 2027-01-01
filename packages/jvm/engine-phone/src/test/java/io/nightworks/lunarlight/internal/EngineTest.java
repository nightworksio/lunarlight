package io.nightworks.lunarlight.internal;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotSame;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.phone.PhoneEngine;
import java.lang.ref.PhantomReference;
import java.lang.ref.Reference;
import java.lang.ref.ReferenceQueue;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;
import kotlin.coroutines.EmptyCoroutineContext;
import kotlin.jvm.functions.Function0;
import kotlinx.coroutines.CoroutineStart;
import kotlinx.coroutines.Dispatchers;
import kotlinx.coroutines.GlobalScope;
import kotlinx.coroutines.InterruptibleKt;
import kotlinx.coroutines.future.FutureKt;
import org.junit.jupiter.api.Test;
import run.endive.runtime.Memory;

/** What the engine does where a call does not go well, and what is left in its memory. */
class EngineTest {
    /** The version every package of the build is at, which the build hands the test. */
    private static final String VERSION = System.getProperty("lunarlight.version");

    private static final Component HLS = PhoneEngine.component("hls", VERSION);

    private static final byte[] LENT =
            "hunter2 is lent for a call".getBytes(StandardCharsets.UTF_8);

    /** The one zone file there is no database for: UTC, in the first version of the format. */
    private static final byte[] UTC = {
        'T', 'Z', 'i', 'f', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 4,
        0, 0, 0, 0, 0, 0, 'U', 'T', 'C', 0
    };

    private static Handle zone() {
        return HLS.run(
                frame ->
                        frame.call("lunarlight_zone_tzif")
                                .bytes(UTC)
                                .made("lunarlight_zone_free"));
    }

    private static String quiet(Handle zone) {
        return HLS.run(
                frame ->
                        frame.call("lunarlight_schedule_quiet")
                                .handle(zone)
                                .text("{\"window\":\"22:00-07:00\",\"at\":[]}")
                                .answered());
    }

    private static Object value(String written) {
        return HLS.run(frame -> frame.call("lunarlight_hls_value").text(written).read());
    }

    /** Wipes what is past the end of the module's memory, which traps as a panic of it does. */
    private static long pastTheEnd() {
        return HLS.engine.invoke("lunarlight_buffer_free", 0xffff0000L, 64);
    }

    private static LunarlightException trapped() {
        return assertThrows(
                LunarlightException.class,
                () ->
                        HLS.run(frame -> pastTheEnd()));
    }

    /** How many handles are not freed. */
    private static int held() {
        Engine engine = HLS.engine;
        return engine.locked(engine.handles::count);
    }

    private static int pages() {
        return HLS.run(frame -> frame.memory().pages());
    }

    /** Whether {@code sought} is anywhere in the module's memory. */
    private static boolean held(byte[] sought) {
        return HLS.run(frame -> held(frame.memory(), sought));
    }

    private static boolean held(Memory memory, byte[] sought) {
        byte[] whole = memory.readBytes(0, memory.pages() * Memory.PAGE_SIZE);
        for (int start = 0; start <= whole.length - sought.length; start++) {
            if (Arrays.equals(sought, Arrays.copyOfRange(whole, start, start + sought.length))) {
                return true;
            }
        }
        return false;
    }

    @Test
    void aPackageOfAnotherVersionIsRefusedAndTheEngineIsNotBroken() {
        Component older = PhoneEngine.component("hls", "0.0.1");
        LunarlightException refused =
                assertThrows(LunarlightException.class, () -> older.run(frame -> "answered"));
        assertEquals(LunarlightException.FAULT, refused.kind());
        assertEquals(
                "the engine carries hls " + VERSION + ", and this package is 0.0.1",
                refused.getMessage());
        assertThrows(
                LunarlightException.class,
                () ->
                        older.keep(
                                frame ->
                                        frame.call("lunarlight_zone_tzif")
                                                .bytes(UTC)
                                                .made("lunarlight_zone_free")));
        assertEquals("YES", Json.object(value("YES")).get("enumerated"));
    }

    @Test
    void aComponentTheEngineIsBuiltWithoutIsRefused() {
        Component redact = PhoneEngine.component("redact", VERSION);
        LunarlightException refused =
                assertThrows(LunarlightException.class, () -> redact.run(frame -> null));
        assertEquals(LunarlightException.FAULT, refused.kind());
        assertEquals("the engine is built without redact", refused.getMessage());
        Handle zone = zone();
        Kept held = redact.held(zone);
        assertThrows(LunarlightException.class, held::close);
        // What was refused is not closed: the package it is of asks it still.
        assertEquals("[]", quiet(zone));
        zone.close();
    }

    @Test
    void aTrapIsAFaultAndTheNextCallStartsAnother() {
        assertEquals("YES", Json.object(value("YES")).get("enumerated"));
        LunarlightException broken = trapped();
        assertEquals(LunarlightException.FAULT, broken.kind());
        assertNull(broken.getCause());
        assertEquals("NO", Json.object(value("NO")).get("enumerated"));
    }

    @Test
    void aNameTheModuleLacksIsAFaultThatLosesNothing() {
        Handle zone = zone();
        LunarlightException missing =
                assertThrows(
                        LunarlightException.class,
                        () -> HLS.run(frame -> HLS.engine.invoke("lunarlight_none")));
        assertEquals(LunarlightException.FAULT, missing.kind());
        assertNull(missing.getCause());
        assertEquals("[]", quiet(zone));
        zone.close();
    }

    @Test
    void whatCannotBeFreedIsLeftAndLosesNothing() {
        Handle zone = zone();
        HLS.run(
                frame -> {
                    HLS.engine.release("lunarlight_none");
                    return null;
                });
        assertEquals("[]", quiet(zone));
        zone.close();
    }

    @Test
    void anEngineThatDoesNotStartIsAFaultEachTimeItIsAsked() {
        int[] asked = {0};
        Component none =
                new Engine(
                                () -> {
                                    asked[0]++;
                                    throw new IllegalStateException("no module");
                                })
                        .component("hls", VERSION);
        for (int time = 1; time <= 2; time++) {
            LunarlightException refused =
                    assertThrows(LunarlightException.class, () -> none.run(frame -> null));
            assertEquals(LunarlightException.FAULT, refused.kind());
            assertEquals("the engine does not start", refused.getMessage());
            assertEquals(time, asked[0]);
        }
    }

    @Test
    void whatABrokenEngineMadeIsLostAndIsNotFreedInTheNext() {
        Handle before = zone();
        assertEquals("[]", quiet(before));
        trapped();
        Handle after = zone();
        LunarlightException refused =
                assertThrows(LunarlightException.class, () -> quiet(before));
        assertEquals(LunarlightException.FAULT, refused.kind());
        // The next engine lays the same things at the same places, so a free there would be this.
        before.close();
        assertEquals("[]", quiet(after));
        after.close();
    }

    @Test
    void whatIsKeptIsMadeAgainToBeAskedAndNotToBeClosed() {
        int[] made = {0};
        Kept kept =
                HLS.keep(
                        frame -> {
                            made[0]++;
                            return frame.call("lunarlight_zone_tzif")
                                    .bytes(UTC)
                                    .made("lunarlight_zone_free");
                        });
        trapped();
        HLS.run(frame -> kept.in(frame));
        assertEquals(2, made[0]);
        trapped();
        kept.close();
        kept.close();
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class,
                        () ->
                                HLS.run(
                                        frame ->
                                                frame.call("lunarlight_schedule_quiet")
                                                        .handle(kept.in(frame))
                                                        .text("{}")
                                                        .answered()));
        assertEquals(LunarlightException.REQUEST, refused.kind());
        assertEquals(2, made[0]);
    }

    @Test
    void whatIsLentWhenItBreaksOffIsWiped() {
        Memory[] broken = new Memory[1];
        assertThrows(
                LunarlightException.class,
                () ->
                        HLS.run(
                                frame -> {
                                    broken[0] = frame.memory();
                                    frame.owned(
                                            frame.call("lunarlight_secret_new")
                                                    .bytes(LENT)
                                                    .optional(null),
                                            "lunarlight_secret_free");
                                    assertTrue(held(broken[0], LENT));
                                    return pastTheEnd();
                                }));
        assertFalse(held(broken[0], LENT));
    }

    @Test
    void whatThereIsNoRoomForIsAFaultAndTheNextCallIsAnswered() {
        Handle before = zone();
        Memory[] full = new Memory[1];
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class,
                        () ->
                                HLS.run(
                                        frame -> {
                                            full[0] = frame.memory();
                                            frame.call("lunarlight_hls_value").bytes(LENT);
                                            assertTrue(held(full[0], LENT));
                                            throw new OutOfMemoryError("no room");
                                        }));
        assertEquals(LunarlightException.FAULT, refused.kind());
        assertTrue(refused.getMessage().contains("no room"), refused.getMessage());
        assertFalse(held(full[0], LENT));
        // Its memory is let go of, so what grew does not stay.
        Memory next = HLS.run(Frame::memory);
        assertNotSame(full[0], next);
        assertEquals("YES", Json.object(value("YES")).get("enumerated"));
        assertEquals(
                LunarlightException.FAULT,
                assertThrows(LunarlightException.class, () -> quiet(before)).kind());
    }

    /** The pages an instance of the engine holds once it is started and has told its versions. */
    private static int started() {
        return HLS.engine
                .within(Integer.MAX_VALUE)
                .component("hls", VERSION)
                .run(frame -> frame.memory().pages());
    }

    @Test
    void anInputPastTheMemorysCeilingIsAFaultAndTheNextCallIsAnswered() {
        int start = started();
        Component small = HLS.engine.within(start + 1).component("hls", VERSION);
        // Longer than the whole ceiling, whatever the instance starts with.
        String past = "x".repeat((start + 2) * Memory.PAGE_SIZE);
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class,
                        () ->
                                small.run(
                                        frame ->
                                                frame.call("lunarlight_hls_value")
                                                        .text(past)
                                                        .read()));
        assertEquals(LunarlightException.FAULT, refused.kind());
        assertTrue(refused.getMessage().contains("does not fit"), refused.getMessage());
        Object answered =
                small.run(frame -> frame.call("lunarlight_hls_value").text("YES").read());
        assertEquals("YES", Json.object(answered).get("enumerated"));
    }

    @Test
    void anInputAsLongAsTheRoomThatIsLeftIsTaken() {
        assertEquals(256, HLS.engine.within(4096).ceilingMiB());
        Engine engine = HLS.engine.within(started() + 1);
        engine.component("hls", VERSION)
                .run(
                        frame -> {
                            String whole = "A".repeat(Math.toIntExact(engine.room()));
                            Object read = frame.call("lunarlight_hls_value").text(whole).read();
                            assertEquals(whole, Json.object(read).get("enumerated"));
                            return null;
                        });
    }

    @Test
    void anInstanceGrownToTheCeilingAndNoFurtherIsKept() {
        Component small = HLS.engine.within(started() + 1).component("hls", VERSION);
        Memory held =
                small.run(
                        frame -> {
                            Memory memory = frame.memory();
                            assertTrue(memory.grow(1) >= 0);
                            return memory;
                        });
        assertSame(held, small.run(Frame::memory));
    }

    @Test
    void anInstanceGrownPastTheCeilingEndsWhereNothingMadeInItIsReached() {
        Component small = HLS.engine.within(started() + 1).component("hls", VERSION);
        Memory grown = small.run(frame -> grown(frame.memory()));
        assertNotSame(grown, small.run(Frame::memory));
        Handle zone =
                small.run(
                        frame ->
                                frame.call("lunarlight_zone_tzif")
                                        .bytes(UTC)
                                        .made("lunarlight_zone_free"));
        Memory held = small.run(frame -> grown(frame.memory()));
        assertSame(held, small.run(Frame::memory));
        Reference.reachabilityFence(zone);
    }

    /** {@code memory}, grown by two pages. */
    private static Memory grown(Memory memory) {
        assertTrue(memory.grow(2) >= 0);
        return memory;
    }

    @Test
    void anInterruptIsLeftForTheCallerAndBreaksNothing() {
        Handle zone = zone();
        Thread.currentThread().interrupt();
        try {
            assertEquals("YES", Json.object(value("YES")).get("enumerated"));
            assertEquals("[]", quiet(zone));
        } finally {
            // Read and taken back, so no later test finds it.
            assertTrue(Thread.interrupted());
        }
        zone.close();
        LunarlightException refused = assertThrows(LunarlightException.class, () -> quiet(zone));
        assertEquals(LunarlightException.REQUEST, refused.kind());
    }

    @Test
    void aCancelledCoroutineEndsTheEngineOfNobody() throws InterruptedException {
        Handle zone = zone();
        // It is cancelled among its calls, once as many have answered.
        CountDownLatch answered = new CountDownLatch(20);
        CountDownLatch ended = new CountDownLatch(1);
        AtomicReference<Object> last = new AtomicReference<>();
        Function0<Object> calls =
                () -> {
                    try {
                        // Whether the cancelling arrives in a call or between two, each answers.
                        while (!Thread.currentThread().isInterrupted()) {
                            value("YES");
                            answered.countDown();
                        }
                        last.set(value("YES"));
                    } finally {
                        ended.countDown();
                    }
                    return "ended";
                };
        CompletableFuture<Object> running =
                FutureKt.future(
                        GlobalScope.INSTANCE,
                        Dispatchers.getIO(),
                        CoroutineStart.DEFAULT,
                        (scope, continuation) ->
                                InterruptibleKt.runInterruptible(
                                        EmptyCoroutineContext.INSTANCE, calls, continuation));
        assertTrue(answered.await(30, TimeUnit.SECONDS));
        running.cancel(true);
        assertTrue(ended.await(30, TimeUnit.SECONDS));
        assertEquals("YES", Json.object(last.get()).get("enumerated"));
        // What another held is still there, so the engine is the one that made it.
        assertEquals("[]", quiet(zone));
        zone.close();
    }

    @Test
    void aNumberBelowNothingIsRefusedBeforeItIsHandedOver() {
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class,
                        () -> HLS.run(frame -> frame.call("a_size").number(-1)));
        assertEquals(LunarlightException.REQUEST, refused.kind());
        assertEquals("YES", Json.object(value("YES")).get("enumerated"));
    }

    @Test
    void anOperationWhoseEngineBrokeOffIsAnsweredNothingMore() {
        LunarlightException after =
                assertThrows(
                        LunarlightException.class,
                        () ->
                                HLS.run(
                                        frame -> {
                                            brokenOff();
                                            return frame.call("lunarlight_hls_value")
                                                    .text("YES")
                                                    .read();
                                        }));
        assertEquals(LunarlightException.FAULT, after.kind());
        // One the process has no room for then has no engine left to end.
        LunarlightException full =
                assertThrows(
                        LunarlightException.class,
                        () ->
                                HLS.run(
                                        frame -> {
                                            brokenOff();
                                            throw new OutOfMemoryError("no room");
                                        }));
        assertTrue(full.getMessage().contains("no room"), full.getMessage());
        assertEquals("YES", Json.object(value("YES")).get("enumerated"));
    }

    /** Breaks the engine off within an operation, which goes on. */
    private static void brokenOff() {
        assertThrows(LunarlightException.class, EngineTest::pastTheEnd);
    }

    @Test
    void aTextThatIsEmptyIsLentAndIsNotNone() {
        HLS.run(
                frame -> {
                    for (String name : new String[] {null, "", "a name"}) {
                        int pointer =
                                frame.owned(
                                        frame.call("lunarlight_secret_new")
                                                .bytes(LENT)
                                                .optional(name),
                                        "lunarlight_secret_free");
                        assertTrue(pointer != 0);
                    }
                    return null;
                });
    }

    @Test
    void whatACallLendsIsWipedWhenItEnds() {
        HLS.run(
                frame -> {
                    int pointer =
                            frame.owned(
                                    frame.call("lunarlight_secret_new").bytes(LENT).optional(null),
                                    "lunarlight_secret_free");
                    assertTrue(pointer != 0);
                    assertTrue(held(LENT));
                    return null;
                });
        assertFalse(held(LENT));
    }

    private static LunarlightException refused() {
        return assertThrows(
                LunarlightException.class,
                () ->
                        HLS.run(
                                frame ->
                                        frame.call("lunarlight_hls_read")
                                                .bytes(LENT)
                                                .text("{}")
                                                .pointers(new int[0])
                                                .read()));
    }

    @Test
    void whatARefusedCallLendsIsWipedToo() {
        assertEquals("not_a_playlist", refused().kind());
        assertFalse(held(LENT));
    }

    @Test
    void whatARefusalSaysIsFreed() {
        for (int warm = 0; warm < 64; warm++) {
            refused();
        }
        int pages = pages();
        for (int call = 0; call < 4096; call++) {
            refused();
        }
        // What as many say would have taken pages, had it stayed.
        assertEquals(pages, pages());
    }

    @Test
    void whatIsLentAnsweredAndMadeIsFreed() {
        String long64 = "A".repeat(64 * 1024);
        for (int warm = 0; warm < 8; warm++) {
            value(long64);
            zone().close();
        }
        int pages = pages();
        for (int call = 0; call < 256; call++) {
            assertEquals(long64, Json.object(value(long64)).get("enumerated"));
            zone().close();
        }
        // 256 calls that kept what they were lent would have taken 256 pages at the least.
        assertEquals(pages, pages());
    }

    /** Asks for what nothing refers to to be collected, and waits for a while until some is. */
    private static void collected() throws InterruptedException {
        ReferenceQueue<Object> gone = new ReferenceQueue<>();
        Reference<Object> dropped = new PhantomReference<>(new Object(), gone);
        System.gc();
        gone.remove(100);
        Reference.reachabilityFence(dropped);
    }

    @Test
    void aHandleNothingRefersToIsFreedByALaterCall() throws InterruptedException {
        int before = held();
        zone();
        for (int turn = 0; turn < 200 && held() > before; turn++) {
            collected();
            value("YES");
        }
        assertEquals(before, held());
    }

    @Test
    void aWholeNumberIsALongAsFarAsOneGoes() {
        assertEquals(Long.MAX_VALUE, Json.read("9223372036854775807"));
        assertEquals(1_000_000_000_000_000_000L, Json.read("1000000000000000000"));
        assertEquals("9223372036854775808", String.valueOf(Json.read("9223372036854775808")));
        assertEquals("1E+999999999", String.valueOf(Json.read("1e999999999")));
        LunarlightException refused =
                assertThrows(LunarlightException.class, () -> Json.whole(Json.read("1.5")));
        assertEquals(LunarlightException.FAULT, refused.kind());
    }
}
