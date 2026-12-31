package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.locale.Tag;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/** A refusal says what its engine said in no language, and withholds what is private. */
class SaidTest {
    @Test
    void aRefusalSaysItsMessageByIdAndWithholdsWhatIsPrivate() {
        LunarlightException refused =
                assertThrows(LunarlightException.class, () -> Tag.parse("en-$"));
        Map<String, @Nullable Object> arguments = new LinkedHashMap<>();
        arguments.put("subtag", null);
        Map<String, @Nullable Object> said = new LinkedHashMap<>();
        said.put("id", "locale.tag.malformed");
        said.put("arguments", arguments);
        assertEquals(said, refused.said());
        Map<String, @Nullable Object> held = Objects.requireNonNull(refused.said());
        assertThrows(UnsupportedOperationException.class, () -> held.put("id", "changed"));
        assertNull(new LunarlightException("kind", "words", Collections.emptyMap()).said());
    }
}
