package io.nightworks.lunarlight.hls;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.PhoneEngine;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * An attribute's value, by each type it reads as (RFC 8216, section 4.2). Each getter answers
 * {@code null} where the value is not of its type.
 */
public final class AttributeValue {
    private final Answer read;

    private AttributeValue(Answer read) {
        this.read = read;
    }

    /** The value {@code text} writes, as {@link Tag#attributes()} has it, or none. */
    public static @Nullable AttributeValue read(String text) {
        Given.here(text, "text");
        Object read =
                PhoneEngine.run(frame -> frame.call("lunarlight_hls_value").text(text).read());
        return read == null ? null : new AttributeValue(Answer.of(read));
    }

    private @Nullable String text(String type) {
        return read.textOrNone(type);
    }

    /** What a quoted string holds. */
    public @Nullable String quoted() {
        return text("quoted");
    }

    /** What a quoted string holds, cut at its commas. */
    public @Nullable List<String> list() {
        return read.orNone("list", Json::texts);
    }

    /** An enumerated string. */
    public @Nullable String enumerated() {
        return text("enumerated");
    }

    /** A decimal integer, which may be past what a {@code long} holds. */
    public @Nullable BigInteger integer() {
        String digits = text("integer");
        return digits == null ? null : new BigInteger(digits);
    }

    /** The digits of a hexadecimal sequence. */
    public @Nullable String hex() {
        return text("hex");
    }

    /** The bytes of a hexadecimal sequence. */
    public byte @Nullable [] hexBytes() {
        String digits = text("hex_bytes");
        if (digits == null) {
            return null;
        }
        byte[] bytes = new byte[digits.length() / 2];
        for (int place = 0; place < bytes.length; place++) {
            bytes[place] = (byte) Integer.parseInt(digits.substring(2 * place, 2 * place + 2), 16);
        }
        return bytes;
    }

    /** A decimal number with no sign. */
    public @Nullable BigDecimal floating() {
        String digits = text("float");
        return digits == null ? null : new BigDecimal(digits);
    }

    /** A decimal number that may have a sign. */
    public @Nullable BigDecimal signedFloating() {
        String digits = text("signed_float");
        return digits == null ? null : new BigDecimal(digits);
    }

    /** A width and a height, in that order. */
    public @Nullable List<BigInteger> resolution() {
        return read.orNone(
                "resolution", sides -> Json.each(sides, side -> new BigInteger(Json.text(side))));
    }
}
