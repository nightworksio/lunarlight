package io.nightworks.lunarlight.webhook;

import java.time.Instant;

/**
 * The application's store of the deliveries it accepted. It may block and may throw what it likes,
 * which refuses the delivery as {@code unkept} and is the refusal's cause.
 *
 * @param <X> the checked exception it throws, such as {@code SQLException}, or {@code
 *     RuntimeException} for one that throws none
 */
public interface Seen<X extends Exception> {
    /**
     * Remembers {@code id} until {@code until}, and answers whether it is new. Looking and
     * remembering are one step, such as an insert that a unique key refuses: with two, two copies
     * that arrive together are both new.
     */
    boolean insert(String id, Instant until) throws X;

    /**
     * Forgets {@code id}, so the next delivery that carries it is new. One it does not hold is
     * forgotten already.
     */
    void release(String id) throws X;
}
