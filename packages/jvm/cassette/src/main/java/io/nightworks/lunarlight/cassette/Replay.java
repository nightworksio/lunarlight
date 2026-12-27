package io.nightworks.lunarlight.cassette;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.UnansweredException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.secret.Lent;
import java.util.Map;

/** A cassette played back: each request is answered what was recorded for it. */
public final class Replay implements Client, AutoCloseable {
    // What it has answered is not known to make another of, so one that is lost stays lost.
    private final Kept kept;

    /**
     * {@code cassette} played back by {@code rules}, which may be closed once this is made.
     *
     * @throws LunarlightException of a path template's own kind where one cannot be read, with its
     *     {@code place}
     */
    public Replay(Cassette cassette, ReplayRules rules) {
        Given.here(cassette, "cassette");
        Given.here(rules, "rules");
        Map<String, Object> written = rules.written();
        kept =
                FullEngine.held(
                        FullEngine.run(
                                frame ->
                                        frame.call("lunarlight_replay_new")
                                                .handle(cassette.in(frame))
                                                .json(written)
                                                .made("lunarlight_replay_free")));
    }

    /**
     * What was recorded for {@code request}.
     *
     * @throws UnansweredException where the cassette has no answer to it, as {@code REFUSED}, and
     *     where it was recorded as unanswered, the way it was
     * @throws LunarlightException of kind {@code request} where it is of a method no client sends
     */
    @Override
    public Response send(Request request) throws UnansweredException {
        Given.here(request, "request");
        Lent lent = new Lent();
        Map<String, Object> written = request.written(lent);
        try {
            return Response.read(
                    Answer.of(
                            FullEngine.run(
                                    frame ->
                                            frame.call("lunarlight_replay_send")
                                                    .handle(kept.in(frame))
                                                    .json(written)
                                                    .pointers(lent.handles(frame))
                                                    .read())));
        } catch (LunarlightException refused) {
            throw Recorder.unanswered(refused);
        }
    }

    /**
     * Holds that each request was one the cassette has, and that each exchange was asked for: what
     * a test ends with.
     *
     * @throws LunarlightException of kind {@code strayed}, with each request that was {@code
     *     unmatched}, in a line without its credentials, and each exchange that was {@code unused},
     *     by its {@code place} and its {@code request}
     */
    public void finish() {
        FullEngine.run(
                frame -> {
                    frame.call("lunarlight_replay_finish").handle(kept.in(frame)).done();
                    return null;
                });
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }
}
