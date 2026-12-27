package io.nightworks.lunarlight.trace;

import java.io.IOException;

/** The application's own client, which sends an export to its collector. */
@FunctionalInterface
public interface Sender {
    /**
     * Sends the request of {@code export}, and answers what the collector answered.
     *
     * @throws IOException where it did not answer, read as {@link
     *     io.nightworks.lunarlight.Unanswered#of} reads one
     */
    Sent send(Export export) throws IOException;
}
