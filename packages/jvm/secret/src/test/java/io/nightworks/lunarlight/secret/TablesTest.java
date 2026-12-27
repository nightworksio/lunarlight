package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;

import io.nightworks.lunarlight.internal.Json;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.IntPredicate;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/** The constants and the tables are the crate's, as its {@code tables.json} writes them. */
class TablesTest {
    private final Map<String, @Nullable Object> tables = read();

    private static Map<String, @Nullable Object> read() {
        try {
            byte[] written = Files.readAllBytes(Paths.get(System.getProperty("lunarlight.tables")));
            return Json.object(Json.read(new String(written, StandardCharsets.UTF_8)));
        } catch (IOException refused) {
            throw new AssertionError(refused);
        }
    }

    /** The ranges of the code points {@code holds} takes, as the crate writes them. */
    private static List<String> ranges(IntPredicate holds) {
        List<String> ranges = new ArrayList<>();
        int first = -1;
        for (int point = 0; point <= Character.MAX_CODE_POINT + 1; point++) {
            boolean held = point <= Character.MAX_CODE_POINT && holds.test(point);
            if (held && first < 0) {
                first = point;
            } else if (!held && first >= 0) {
                ranges.add(String.format(Locale.ROOT, "%04X..%04X", first, point - 1));
                first = -1;
            }
        }
        return ranges;
    }

    @Test
    void everyCodePointIsReadAsTheCrateReadsIt() {
        assertEquals(tables.get("UNICODE_VERSION"), UnicodeTables.VERSION);
        assertEquals(Json.texts(tables.get("ALPHABETIC")), ranges(Characters::isAlphabetic));
        assertEquals(Json.texts(tables.get("LOWERCASE")), ranges(Characters::isLowercase));
        assertEquals(Json.texts(tables.get("NUMERIC")), ranges(Characters::isNumeric));
        assertEquals(Json.texts(tables.get("WHITE_SPACE")), ranges(Characters::isWhite));
    }

    @Test
    void theWordsAndTheRedactionsAreTheCrates() {
        assertEquals(tables.get("REDACTED"), Secret.REDACTED);
        assertEquals(tables.get("NAMED") + "A]", Secret.redaction("A"));
        assertEquals(tables.get("STAND_IN"), Secret.STAND_IN);
        assertEquals(tables.get("KEY_LENGTH"), (long) Withholder.KEY_LENGTH);
        Map<String, @Nullable Object> pieces = Json.object(tables.get("KEY_PIECES"));
        assertEquals(pieces.get("SHORT"), (long) Drawn.SHORT);
        assertEquals(pieces.get("MOST_NUMBER"), (long) Drawn.MOST_NUMBER);
        assertEquals(pieces.get("COMMIT"), (long) Drawn.COMMIT);
        assertEquals(pieces.get("JOINTS"), Drawn.JOINTS);
        assertEquals(Json.texts(tables.get("SEGMENT_WORDS")), SettingNames.SEGMENT_WORDS);
        assertEquals(Json.texts(tables.get("KEY_NAMES")), SettingNames.KEY_NAMES);
        assertEquals(Json.texts(tables.get("COMMIT_WORDS")), SettingNames.COMMIT_WORDS);
        assertEquals(Json.texts(tables.get("KEY_KINDED")), Prefix.KINDED);
        Map<String, Object> prefixes = new LinkedHashMap<>();
        for (Prefix prefix : Prefix.ALL) {
            Map<String, Object> follows = new LinkedHashMap<>();
            follows.put("joints", prefix.joints);
            follows.put("least", (long) prefix.least);
            prefixes.put(prefix.text, follows);
        }
        assertEquals(tables.get("KEY_PREFIXES"), prefixes);
        assertEquals(Json.texts(tables.get("CREDENTIAL_WORDS")), SettingNames.CREDENTIAL_WORDS);
        assertEquals(Json.texts(tables.get("ACCOUNT_WORDS")), SettingNames.ACCOUNT_WORDS);
        assertEquals(Json.texts(tables.get("WHOLE_WORDS")), SettingNames.WHOLE_WORDS);
        assertEquals(Json.texts(tables.get("SECRET_HEADERS")), SettingNames.SECRET_HEADERS);
    }
}
