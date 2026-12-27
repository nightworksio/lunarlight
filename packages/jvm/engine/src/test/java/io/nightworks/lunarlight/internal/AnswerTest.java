package io.nightworks.lunarlight.internal;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import java.util.Arrays;
import java.util.List;
import java.util.function.Function;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

/** An answer that is not what it should be is a fault, and never the mild case. */
class AnswerTest {
    private enum Kind {
        TIMED_OUT
    }

    private static final Answer ANSWER =
            Answer.of(
                    Json.read(
                            "{\"text\":\"a\",\"count\":7,\"flag\":false,\"none\":null,"
                                    + "\"kind\":\"timed_out\",\"pairs\":[[\"a\",\"b\"]],"
                                    + "\"long\":4294967296,\"base64\":\"aGk=\",\"bad\":\"*\"}"));

    private static void fault(Executable read) {
        assertEquals(
                LunarlightException.FAULT,
                assertThrows(LunarlightException.class, read).kind());
    }

    @Test
    void whatIsThereIsRead() {
        assertEquals("a", ANSWER.text("text"));
        assertEquals("a", ANSWER.textOrNone("text"));
        assertEquals(7, ANSWER.count("count"));
        assertEquals(4_294_967_296L, ANSWER.whole("long"));
        assertFalse(ANSWER.flag("flag"));
        assertEquals(Kind.TIMED_OUT, ANSWER.word("kind", Kind.values()));
        assertEquals(
                Arrays.asList(Arrays.asList("a", "b")), ANSWER.each("pairs", Json::pair));
        assertEquals(2, ANSWER.read("base64", Json::decoded).length);
        assertNull(ANSWER.textOrNone("none"));
        assertNull(ANSWER.omissible("none", Json::text));
        assertNull(ANSWER.omissible("missing", Json::text));
    }

    @Test
    void whatIsMissingIsNoAnswer() {
        List<Function<String, Object>> reads =
                Arrays.asList(
                        ANSWER::text,
                        ANSWER::textOrNone,
                        ANSWER::count,
                        ANSWER::whole,
                        ANSWER::flag,
                        name -> ANSWER.word(name, Kind.values()),
                        name -> ANSWER.each(name, Json::text));
        for (Function<String, Object> read : reads) {
            fault(() -> read.apply("missing"));
        }
    }

    @Test
    void whatIsNullIsNoneOnlyWhereItMayBe() {
        fault(() -> ANSWER.text("none"));
        fault(() -> ANSWER.flag("none"));
        fault(() -> ANSWER.whole("none"));
        fault(() -> ANSWER.each("none", Json::text));
    }

    @Test
    void whatIsOfAnotherTypeIsNoAnswer() {
        fault(() -> ANSWER.text("count"));
        fault(() -> ANSWER.textOrNone("count"));
        fault(() -> ANSWER.omissible("count", Json::text));
        fault(() -> ANSWER.flag("text"));
        fault(() -> ANSWER.count("long"));
        fault(() -> ANSWER.word("text", Kind.values()));
        fault(() -> ANSWER.each("text", Json::text));
        fault(() -> ANSWER.object("text"));
        fault(() -> ANSWER.read("bad", Json::decoded));
        fault(() -> ANSWER.read("text", Json::instant));
        fault(() -> Json.pair(Json.read("[\"a\"]")));
        fault(() -> Answer.of(null));
    }

    @Test
    void aDocumentIsHandedOnAsItIsWritten() {
        String written = "{ \"value\" : {\"a\": 1.0 ,\"b\":[ 1e2 ]} , \"report\":{}}";
        assertEquals(
                "{\"a\": 1.0 ,\"b\":[ 1e2 ]}", Json.members(written, "value").get("value"));
        String nested = "[{\"b]\":\"}\\\"\"},[ ]]";
        assertEquals(nested, Json.members("{\"a\":" + nested + " }", "a").get("a"));
        assertEquals("-0.0", Json.write(Json.read("-0.0")));
        assertTrue(Json.members("{}").isEmpty());
        fault(() -> Json.members("{\"a\":[1}"));
        fault(() -> Json.members("{\"a\":]}"));
        fault(() -> Json.members("{\"a\":\"b"));
        fault(() -> Json.members("{\"a\":tru}"));
        fault(() -> Json.members(written, "document"));
        fault(() -> Json.members("[]"));
    }

    @Test
    void aQuestionForAnotherPortIsNotAnswered() {
        String asked = "{\"port\":\"http\",\"call\":\"send\"}";
        assertEquals("send", Answer.asked(asked, "http", "send").text("call"));
        fault(() -> Answer.asked(asked, "resolver", "send"));
        fault(() -> Answer.asked(asked, "http", "addresses"));
    }
}
