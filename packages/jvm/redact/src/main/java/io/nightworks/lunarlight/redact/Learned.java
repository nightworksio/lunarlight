package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.internal.Told;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.util.ArrayList;
import java.util.List;
import java.util.function.BiFunction;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * Values learned while the process runs, such as a token minted at run time, each held until it can
 * no longer be valid and none let go before its time.
 *
 * <p>They are the engine's alone, so where the engine breaks off, every call is refused as a {@code
 * fault} from then on: a redactor that knew none of them would let them through.
 */
public final class Learned implements AutoCloseable {
    private final Handle handle;
    private final @Nullable Told told;

    private Learned(Handle handle, @Nullable Told told) {
        this.handle = handle;
        this.told = told;
    }

    /**
     * Values for a redactor of {@code rules}, each shorter than {@code shortest} characters left
     * alone.
     */
    public static Builder of(int shortest, Rules rules) {
        Given.here(rules, "rules");
        return new Builder(shortest, rules);
    }

    private <T extends @Nullable Object> T run(Function<Frame, T> work) {
        return PackageEngine.ENGINE.run(told == null ? work : told.telling(work));
    }

    private Frame.Call call(Frame frame, String function) {
        return frame.call(function).handle(handle);
    }

    /** Holds {@code secret} as long as the process runs, or past its expiry where it has one. */
    public void keep(Secret secret) {
        Given.here(secret, "secret");
        run(
                frame -> {
                    int lent = Lent.handle(frame, secret);
                    call(frame, "lunarlight_learned_keep").owned(lent).done();
                    return null;
                });
    }

    /** Holds {@code secret}, which expires at {@code expires}, until it can no longer be valid. */
    public void keepUntil(Secret secret, Instant expires) {
        Given.here(secret, "secret");
        Given.here(expires, "expires");
        run(
                frame -> {
                    int lent = Lent.handle(frame, secret);
                    call(frame, "lunarlight_learned_keep_until").owned(lent).moment(expires).done();
                    return null;
                });
    }

    /**
     * Holds every secret of {@code text}: one that has an expiry until the margin past it, and any
     * other for the time retained after it was last sent.
     */
    public void sent(SecretText text) {
        Given.here(text, "text");
        Lent lent = new Lent();
        String written = Json.write(lent.pieces(text));
        run(
                frame -> {
                    int[] handles = lent.handles(frame);
                    call(frame, "lunarlight_learned_sent").text(written).numbers(handles).done();
                    return null;
                });
    }

    /** How many values are many, for a caller to warn as it nears it. */
    public int many() {
        return run(frame -> call(frame, "lunarlight_learned_many").counted());
    }

    /** How many values are held where that is more than are many, told once each time it is so. */
    public @Nullable Integer crowded() {
        return run(frame -> call(frame, "lunarlight_learned_crowded").countedWhere());
    }

    /** A redactor of the rules and of every value held now. */
    public Redactor redactor() {
        return new Redactor(made("lunarlight_learned_redactor", Redactor.FREE));
    }

    /** A gate of every value held now that is not too short. */
    public Gate gate() {
        return new Gate(made("lunarlight_learned_gate", Gate.FREE));
    }

    private Kept made(String function, String free) {
        return PackageEngine.ENGINE.held(run(frame -> call(frame, function).made(free)));
    }

    /** Frees what the engine holds of it. What it made is still good. */
    @Override
    public void close() {
        handle.close();
    }

    /** How long values are held, before there are any. */
    public static final class Builder {
        private static final String FREE = "lunarlight_learned_free";

        private final int shortest;
        private final Rules rules;
        private final List<BiFunction<Frame, Handle, Frame.Call>> steps = new ArrayList<>();
        private @Nullable Clock clock = Clock.systemUTC();

        private Builder(int shortest, Rules rules) {
            this.shortest = shortest;
            this.rules = rules;
        }

        private Builder with(BiFunction<Frame, Handle, Frame.Call> step) {
            steps.add(step);
            return this;
        }

        /** The clock a value is let go of by, which is the system's unless it is set. */
        public Builder clock(Clock clock) {
            Given.here(clock, "clock");
            this.clock = clock;
            return this;
        }

        /** The same without a clock, so nothing is let go of, whenever it expires. */
        public Builder forGood() {
            clock = null;
            return this;
        }

        /**
         * How long a value is held past its expiry: 10 minutes unless it is set. One below none is
         * refused when the values are built.
         */
        public Builder margin(Duration margin) {
            Given.here(margin, "margin");
            return with((frame, held) -> lasting(frame, held, "margin", margin));
        }

        /**
         * How long a value that was only sent is held: 24 hours unless it is set. One below none is
         * refused when the values are built.
         */
        public Builder retained(Duration retained) {
            Given.here(retained, "retained");
            return with((frame, held) -> lasting(frame, held, "retained", retained));
        }

        private static Frame.Call lasting(
                Frame frame, Handle held, String what, Duration duration) {
            double seconds = duration.getSeconds() + duration.getNano() / 1e9;
            return frame.call("lunarlight_learned_" + what).handle(held).fraction(seconds);
        }

        /** How many values are many: 4096 unless it is set. */
        public Builder crowdedPast(int many) {
            return with(
                    (frame, held) ->
                            frame.call("lunarlight_learned_crowded_past")
                                    .handle(held)
                                    .number(many));
        }

        /** Each value taken out in every spelling as well. */
        public Builder spelled() {
            return with((frame, held) -> frame.call("lunarlight_learned_spelled").handle(held));
        }

        /**
         * The values, of which there are none yet.
         *
         * @throws io.nightworks.lunarlight.LunarlightException as {@link Redactor} refuses rules,
         *     and of kind {@code request} where they hand values over
         */
        public Learned build() {
            Told told = clock == null ? null : new Told(clock);
            Function<Frame, Handle> makes = frame -> made(frame, told);
            return new Learned(
                    PackageEngine.ENGINE.run(told == null ? makes : told.telling(makes)), told);
        }

        private Handle made(Frame frame, @Nullable Told told) {
            Lent lent = new Lent();
            Handle held =
                    frame.call("lunarlight_learned_new")
                            .json(rules.written(lent))
                            .number(shortest)
                            .numbers(lent.handles(frame))
                            .made(FREE);
            if (told != null) {
                Frame.Call timed = frame.call("lunarlight_learned_told");
                held = then(held, timed.handle(held).handle(told.in(frame)));
            }
            for (BiFunction<Frame, Handle, Frame.Call> step : steps) {
                held = then(held, step.apply(frame, held));
            }
            return held;
        }

        /** What {@code call} makes of {@code held}, which is freed whether it makes it or not. */
        private static Handle then(Handle held, Frame.Call call) {
            try {
                return call.made(FREE);
            } finally {
                held.close();
            }
        }
    }
}
