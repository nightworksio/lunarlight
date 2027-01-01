package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.locale.Addressing;
import io.nightworks.lunarlight.locale.Tag;
import io.nightworks.lunarlight.messageformat.Message;
import io.nightworks.lunarlight.messageformat.Problem;
import io.nightworks.lunarlight.messageformat.Syntax;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.trace.Attributes;
import io.nightworks.lunarlight.trace.Endpoint;
import io.nightworks.lunarlight.trace.Options;
import io.nightworks.lunarlight.trace.Span;
import io.nightworks.lunarlight.trace.SpanKind;
import io.nightworks.lunarlight.trace.Tracer;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.junit.jupiter.api.Test;

/** What is said where a text or a number is none of the plain ones: its place, and its name. */
class SpokenTest {
    @Test
    void aNumberThatIsNoneOrWithoutEndIsSentByItsName() {
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint =
                        Endpoint.json(SecretText.of("https://collector.example/v1/traces"));
                Tracer tracer = new Tracer("shop", endpoint, redactor, Options.STANDARD)) {
            try (Span span = tracer.begin("one", SpanKind.INTERNAL)) {
                span.set(
                        Attributes.NONE
                                .with("none", Double.NaN)
                                .withFractions("ends", Double.NEGATIVE_INFINITY, 0.5));
            }
            String body = new String(tracer.take().body(), StandardCharsets.UTF_8);
            for (String there : new String[] {"\"NaN\"", "\"-Infinity\"", "0.5"}) {
                assertTrue(body.contains(there), body);
            }
        }
    }

    @Test
    void aProblemOfAMessagePrintsWhereItIs() {
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class, () -> Message.parse("a\n{$b", Syntax.MF2));
        List<Problem> problems = Problem.of(refused);
        Problem first = problems.get(0);
        assertEquals(
                first.kind() + " at line " + first.line() + ", byte " + first.start(),
                first.toString());
        assertEquals(2, first.line());
    }

    @Test
    void aWordIsFoundWhereJavaCountsIt() {
        // A face is four bytes of UTF-8 and two characters of Java.
        String text = "\uD83D\uDE00 wie geht es dir?";
        List<Addressing.Mark> marks = Tag.parse("de").addressMarks(text);
        assertEquals(1, marks.size());
        Addressing.Mark found = marks.get(0);
        assertEquals("dir", text.substring(found.start(), found.end()));
    }
}
