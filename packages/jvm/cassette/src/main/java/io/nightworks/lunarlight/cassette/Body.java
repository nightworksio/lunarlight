package io.nightworks.lunarlight.cassette;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.Collections;
import java.util.Map;

/** A body as a cassette writes one: its text, or its bytes in base64 where they are not UTF-8. */
final class Body {
    private Body() {}

    static Map<String, Object> written(byte[] body) {
        try {
            String text =
                    StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(body)).toString();
            return Collections.singletonMap("text", text);
        } catch (CharacterCodingException bytes) {
            return Collections.singletonMap("base64", Base64.getEncoder().encodeToString(body));
        }
    }

    static byte[] read(Object written) {
        Answer read = Answer.of(written);
        String text = read.omissible("text", Json::text);
        if (text != null) {
            return text.getBytes(StandardCharsets.UTF_8);
        }
        try {
            return Base64.getDecoder().decode(read.text("base64"));
        } catch (IllegalArgumentException none) {
            throw Json.unread();
        }
    }
}
