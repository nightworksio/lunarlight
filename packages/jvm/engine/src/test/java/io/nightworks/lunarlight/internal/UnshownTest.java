package io.nightworks.lunarlight.internal;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/** Nothing that writes an object by itself writes what one is told to show nowhere. */
class UnshownTest {
    private static final String VALUE = "hunter2";

    @Test
    void neitherPrintsNorWritesWhatItHolds() throws IOException {
        Unshown<String> unshown = new Unshown<>(VALUE);
        assertEquals(VALUE, unshown.get());
        assertEquals("[not shown]", unshown.toString());
        ByteArrayOutputStream written = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(written)) {
            out.writeObject(unshown);
        }
        String shown = new String(written.toByteArray(), StandardCharsets.ISO_8859_1);
        assertFalse(shown.contains(VALUE));
        try (ObjectInputStream in =
                new ObjectInputStream(new ByteArrayInputStream(written.toByteArray()))) {
            assertThrows(InvalidObjectException.class, in::readObject);
        }
    }

    @Test
    void aLibraryThatWritesFieldsLeavesItOut() {
        for (Field field : Unshown.class.getDeclaredFields()) {
            int modifiers = field.getModifiers();
            assertTrue(
                    Modifier.isTransient(modifiers) || Modifier.isStatic(modifiers),
                    field.getName());
        }
    }
}
