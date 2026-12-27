package io.nightworks.lunarlight.cassette;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.Unanswered;
import io.nightworks.lunarlight.UnansweredException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.internal.Told;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.secret.Lent;
import java.io.IOException;
import java.time.Clock;
import java.util.Collections;
import java.util.Map;
import java.util.concurrent.atomic.AtomicReference;

/** Sends each request through the application's own client, and records it with its answer. */
public final class Recorder implements Client, AutoCloseable {
    private final Client client;
    private final Told told;

    // A recording that lost what an engine held of it is no recording, so it is not begun again.
    private final Kept kept;

    /** A recorder of {@code recording} that sends through {@code client}. */
    public Recorder(Client client, Recording recording) {
        this(client, recording, Clock.systemUTC());
    }

    /**
     * The same, that reads the time from {@code clock}.
     *
     * @throws LunarlightException of the scrub's own kind where its rules make no redactor
     */
    public Recorder(Client client, Recording recording, Clock clock) {
        Given.here(client, "client");
        Given.here(recording, "recording");
        Given.here(clock, "clock");
        this.client = client;
        told = new Told(clock);
        Lent lent = new Lent();
        Map<String, Object> written = recording.written(lent);
        kept =
                FullEngine.held(
                        FullEngine.run(
                                frame ->
                                        frame.call("lunarlight_recorder_new")
                                                .json(written)
                                                .pointers(lent.handles(frame))
                                                .handle(told.in(frame))
                                                .made("lunarlight_recorder_free")));
    }

    /**
     * What the client answers {@code request}, which is recorded.
     *
     * @throws IOException what the client threw, which is recorded as the way the request went
     *     unanswered, and an {@link UnansweredException} where it is one no client sends
     * @throws LunarlightException of kind {@code request} where it is of a method no client sends
     */
    @Override
    public Response send(Request request) throws IOException {
        Given.here(request, "request");
        Lent lent = new Lent();
        Map<String, Object> written = request.written(lent);
        AtomicReference<IOException> failed = new AtomicReference<>();
        String answered;
        try {
            answered =
                    FullEngine.run(
                            told.telling(
                                    frame ->
                                            sending(frame, written, lent)
                                                    .asking(
                                                            asked ->
                                                                    sent(asked, request, failed))));
        } catch (LunarlightException refused) {
            IOException failure = failed.get();
            throw failure == null ? unanswered(refused) : failure;
        }
        return Response.read(Answer.of(Json.read(answered)));
    }

    private Frame.Call sending(Frame frame, Map<String, Object> written, Lent lent) {
        return frame.call("lunarlight_recorder_send")
                .handle(kept.in(frame))
                .json(written)
                .pointers(lent.handles(frame));
    }

    /** What the client answers, as the engine reads it, with the time it was answered told. */
    private String sent(String asked, Request request, AtomicReference<IOException> failed) {
        Answer.asked(asked, "http", "send");
        Map<String, ?> answer;
        try {
            answer = Collections.singletonMap("ok", client.send(request).written());
        } catch (IOException failure) {
            failed.set(failure);
            answer = Collections.singletonMap("error", Word.of(Unanswered.of(failure)));
        }
        FullEngine.run(told.telling(frame -> null));
        return Json.write(answer);
    }

    /** {@code refused} as a client's failure, where it is of a request that went unanswered. */
    static UnansweredException unanswered(LunarlightException refused) {
        for (Unanswered why : Unanswered.values()) {
            if (Word.of(why).equals(refused.kind())) {
                return new UnansweredException(why, String.valueOf(refused.getMessage()));
            }
        }
        throw refused;
    }

    /**
     * What was recorded, scrubbed: what a test writes to a file.
     *
     * @throws LunarlightException of kind {@code leak} where a credential is still in it, with the
     *     {@code places} it is at
     */
    public Cassette cassette() {
        return FullEngine.run(
                told.telling(
                        frame ->
                                new Cassette(
                                        frame.call("lunarlight_recorder_cassette")
                                                .handle(kept.in(frame))
                                                .made(Cassette.FREE))));
    }

    /** Frees it, with what it recorded. */
    @Override
    public void close() {
        kept.close();
    }
}
