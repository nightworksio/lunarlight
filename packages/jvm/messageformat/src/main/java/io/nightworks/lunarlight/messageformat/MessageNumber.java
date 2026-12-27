package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import org.jspecify.annotations.Nullable;

/** A number as MessageFormat 2 writes one, held as its text, so {@code 1.0} is not {@code 1}. */
public final class MessageNumber {
    private final String text;

    MessageNumber(String text) {
        this.text = text;
    }

    /**
     * The number {@code text} writes: {@code 1e3} is {@code 1000}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code not_a_number} where it
     *     writes none, or one of more digits than a message takes
     */
    public static MessageNumber parse(String text) {
        Given.here(text, "text");
        return new MessageNumber(
                FullEngine.run(
                        frame ->
                                frame.call("lunarlight_messageformat_number")
                                        .text(text)
                                        .answered()));
    }

    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof MessageNumber && text.equals(((MessageNumber) other).text);
    }

    @Override
    public int hashCode() {
        return text.hashCode();
    }

    /** The number as it is written. */
    @Override
    public String toString() {
        return text;
    }
}
