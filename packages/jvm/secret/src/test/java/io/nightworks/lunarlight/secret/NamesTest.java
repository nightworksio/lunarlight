package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Arrays;
import java.util.Collections;
import org.junit.jupiter.api.Test;

/** How a name is read: its letters, the words it is made of, and what opens a vendor's key. */
class NamesTest {
    private static boolean opens(String prefix, String read) {
        for (Prefix each : Prefix.ALL) {
            if (each.text.equals(prefix)) {
                return each.opensAKeyIn(read);
            }
        }
        throw new AssertionError("no key opens with " + prefix);
    }

    @Test
    void everyLetterOfANameIsReadInEitherCase() {
        assertEquals("azbc09", SettingNames.plain("A_Z-b C09"));
        assertEquals("AZ_BC09", SettingNames.upper("az_bC09"));
    }

    @Test
    void aNameIsReadByItsWords() {
        assertEquals(Collections.singletonList("AB"), SettingNames.words("AB"));
        assertEquals(Arrays.asList("A", "Bc", "d"), SettingNames.words("ABc-d"));
        assertEquals(Arrays.asList("az", "Bz"), SettingNames.words("azBz"));
        // What is past ASCII is a small letter, from the first of it on.
        assertEquals(Collections.singletonList("\u0080"), SettingNames.words("\u0080"));
    }

    @Test
    void aPlaceholderIsNamedByWhatItHolds() {
        for (String name : Arrays.asList("key", "keys", "{key}", "{api-keys}")) {
            assertTrue(SettingNames.isAKeyName(name), name);
        }
        for (String name : Arrays.asList("", "{", "}", "{}", "{key", "key}", "s")) {
            assertFalse(SettingNames.isAKeyName(name), name);
        }
    }

    @Test
    void aKeyIsAsLongAsItsVendorsAre() {
        String body = "A".repeat(16);
        assertTrue(opens("AKIA", "AKIA" + body));
        assertTrue(opens("AKIA", "-AKIA" + body));
        assertFalse(opens("AKIA", "AKIA" + "A".repeat(15)));
        assertFalse(opens("AKIA", "xAKIA" + body));
        // One that stands within a word hides none that does not.
        assertTrue(opens("AKIA", "xAKIA" + body + " AKIA" + body));
        assertTrue(opens("sk-proj-", "sk-proj-" + "_".repeat(20)));
        assertFalse(opens("sk-proj-", "sk-proj-" + ".".repeat(20)));
    }

    @Test
    void aKeyOfAKindSaysItAndItsVersion() {
        String prefix = "sk-ant-";
        String body = "a".repeat(20);
        for (String kind : Arrays.asList("az", "abcdefgh")) {
            assertTrue(opens(prefix, prefix + kind + "03-" + body), kind);
            assertFalse(opens(prefix, prefix + kind + "03-" + body.substring(1)), kind);
            assertFalse(opens(prefix, prefix + kind + "03"), kind);
            assertFalse(opens(prefix, prefix + kind + "0-" + body), kind);
            assertFalse(opens(prefix, prefix + kind + "03_" + body), kind);
            assertFalse(opens(prefix, prefix + kind), kind);
        }
        for (String kind : Arrays.asList("", "a", "abcdefghi", "aB")) {
            assertFalse(opens(prefix, prefix + kind + "03-" + body), kind);
        }
    }
}
