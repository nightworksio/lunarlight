package io.nightworks.lunarlight.internal;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/** What the engine hands over is read where {@code bindings/c/layout.json} lays it out. */
class LayoutTest {
    private static Map<String, @Nullable Object> read() {
        try {
            byte[] written =
                    Files.readAllBytes(Paths.get(System.getProperty("lunarlight.layout")));
            return Json.object(Json.read(new String(written, StandardCharsets.UTF_8)));
        } catch (IOException refused) {
            throw new AssertionError(refused);
        }
    }

    /** The bytes of {@code name} in {@code within}, which the table writes in words. */
    private static int bytes(Map<String, @Nullable Object> within, String name, int word) {
        Object words = within.get(name);
        if (!(words instanceof Long)) {
            throw new AssertionError("the layout writes no number as " + name);
        }
        return Math.toIntExact((Long) words) * word;
    }

    @Test
    void aWordStartsWhereFourDividesItsPlace() {
        int[][] places = {{0, 0}, {1, 4}, {3, 4}, {4, 4}, {5, 8}};
        for (int[] place : places) {
            assertEquals(place[1], Frame.aligned(place[0]));
        }
        assertEquals(4, Frame.room(0));
        assertEquals(12, Frame.room(2));
    }

    @Test
    void aFailureIsReadWhereTheEngineWritesIt() {
        Map<String, @Nullable Object> layout = read();
        Map<String, @Nullable Object> failure = Json.object(layout.get("failure"));
        int word = bytes(layout, "word", 1);
        assertEquals(Frame.POINTER_BYTES, word);
        assertEquals(Frame.STR_BYTES, bytes(layout, "str", word));
        assertEquals(Frame.BUFFER_BYTES, bytes(layout, "buffer", word));
        assertEquals(0, bytes(failure, "kind", word));
        assertEquals(Frame.FAILURE_MESSAGE, bytes(failure, "message", word));
        assertEquals(Frame.FAILURE_DETAIL, bytes(failure, "detail", word));
        assertEquals(Frame.FAILURE_SAID, bytes(failure, "said", word));
        assertEquals(Frame.FAILURE_BYTES, bytes(failure, "size", word));
        assertEquals(Frame.FAILURE + bytes(failure, "size", word), Frame.HANDLE);
    }
}
