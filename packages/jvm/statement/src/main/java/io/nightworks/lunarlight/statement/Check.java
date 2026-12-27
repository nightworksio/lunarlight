package io.nightworks.lunarlight.statement;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import org.jspecify.annotations.Nullable;

/** Whether the entries of a statement come to its balances. */
public final class Check {
    private final Outcome outcome;
    private final @Nullable String why;
    private final @Nullable Long difference;
    private final @Nullable String currency;

    private Check(
            Outcome outcome,
            @Nullable String why,
            @Nullable Long difference,
            @Nullable String currency) {
        this.outcome = outcome;
        this.why = why;
        this.difference = difference;
        this.currency = currency;
    }

    static Check read(@Nullable Object item) {
        if ("balanced".equals(item)) {
            return new Check(Outcome.BALANCED, null, null, null);
        }
        Answer read = Answer.of(item);
        String why = read.omissible("unchecked", Json::text);
        if (why != null) {
            return new Check(Outcome.UNCHECKED, why, null, null);
        }
        Answer off = read.object("unbalanced").object("difference");
        return new Check(Outcome.UNBALANCED, null, off.whole("minor"), off.text("currency"));
    }

    /** What it came to. */
    public Outcome outcome() {
        return outcome;
    }

    /** Why it could not be checked, such as {@code no_opening}, or none where it was. */
    public @Nullable String why() {
        return why;
    }

    /** What it is off by, in the smallest unit of its currency, or none where it is not off. */
    public @Nullable Long difference() {
        return difference;
    }

    /** The currency of the difference, or none where there is no difference. */
    public @Nullable String currency() {
        return currency;
    }

    @Override
    public String toString() {
        return outcome + (why == null ? "" : ", " + why);
    }

    /** What a check comes to. */
    public enum Outcome {
        /** The entries come to the balances. */
        BALANCED,
        /** The file does not say what it takes to tell. */
        UNCHECKED,
        /** They do not. */
        UNBALANCED
    }
}
