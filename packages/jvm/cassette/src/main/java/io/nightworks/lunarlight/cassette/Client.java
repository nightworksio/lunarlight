package io.nightworks.lunarlight.cassette;

import java.io.IOException;

/**
 * What sends a request: the application's own client, which a {@link Recorder} sends through, and
 * the recorder and a {@link Replay} themselves, so code under test is handed any of the three.
 */
@FunctionalInterface
public interface Client {
    /**
     * Sends {@code request}.
     *
     * @throws IOException where it goes unanswered, read as {@link
     *     io.nightworks.lunarlight.Unanswered#of} reads one
     */
    Response send(Request request) throws IOException;
}
