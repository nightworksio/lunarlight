package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.Unanswered;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.internal.Word;
import java.io.IOException;
import java.time.Instant;
import java.util.Collections;
import java.util.Map;
import java.util.function.BiFunction;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;

/** What a tracer, a meter and a logger have in common: what they keep, and how it is sent. */
final class Records {
    private final String name;
    private final Kept kept;

    /** What {@code kept} holds, whose functions the engine names after {@code name}. */
    Records(String name, Kept kept) {
        this.name = name;
        this.kept = kept;
    }

    Frame.Call call(Frame frame, String function) {
        return frame.call("lunarlight_trace_" + name + "_" + function).handle(kept.in(frame));
    }

    Counts counts() {
        return new Counts(Answer.of(PackageEngine.ENGINE.run(
                frame -> call(frame, "counts").read())));
    }

    int pending() {
        return PackageEngine.ENGINE.run(frame -> call(frame, "pending").counted());
    }

    boolean due(Instant now) {
        return PackageEngine.ENGINE.run(frame -> call(frame, "due").moment(now).holds());
    }

    @Nullable Export take() {
        return take((frame, call) -> call);
    }

    /** What is taken to be sent, by a call that {@code lends} what else it takes. */
    @Nullable Export take(BiFunction<Frame, Frame.Call, Frame.Call> lends) {
        return PackageEngine.ENGINE.run(
                frame -> {
                    Handle held =
                            lends.apply(frame, call(frame, "take"))
                                    .madeOrNone("lunarlight_trace_export_free");
                    return held == null ? null : Export.of(frame, held);
                });
    }

    int settle(Export export, Sent sent) {
        return settle(export, sent.written(), sent.body);
    }

    int settle(Export export, IOException failure) {
        try {
            return unanswered(export, Unanswered.of(failure));
        } catch (LunarlightException lost) {
            if (lost.getCause() == null) {
                lost.initCause(failure);
            }
            throw lost;
        }
    }

    private int unanswered(Export export, Unanswered why) {
        return settle(
                export, Collections.singletonMap("unanswered", Word.of(why)), new byte[0]);
    }

    private int settle(Export export, Map<String, Object> answer, byte[] body) {
        return PackageEngine.ENGINE.run(
                frame ->
                        call(frame, "settle")
                                .number(export.records())
                                .json(answer)
                                .bytes(body)
                                .counted());
    }

    /** Sends what is held as this is asked, {@code batch} records at a time. */
    int flush(int batch, Sender sender) {
        int pending = pending();
        int rounds = pending / batch + (pending % batch == 0 ? 0 : 1);
        return flush(rounds, this::take, sender);
    }

    /** Sends what {@code take} takes, so many times at most, or until there is nothing. */
    int flush(int rounds, Supplier<@Nullable Export> take, Sender sender) {
        int taken = 0;
        for (int round = 0; round < rounds; round++) {
            Export export = take.get();
            if (export == null) {
                break;
            }
            taken += sent(export, sender);
        }
        return taken;
    }

    private int sent(Export export, Sender sender) {
        Sent sent;
        try {
            sent = sender.send(export);
        } catch (IOException failure) {
            return settle(export, failure);
        } catch (RuntimeException broken) {
            // What it was sending is counted as lost, and the sender's own failure is what is said.
            try {
                unanswered(export, Unanswered.BROKEN);
            } catch (LunarlightException lost) {
                broken.addSuppressed(lost);
            }
            throw broken;
        }
        return settle(export, sent);
    }

    void close() {
        kept.close();
    }
}
