package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import java.util.Map;

/**
 * A stream that is redacted piece by piece, by one thread at a time.
 *
 * <p>What it has read is the engine's alone, so where the engine breaks off, a stream is refused as
 * a {@code fault} from then on, and nothing that was not redacted leaves it.
 */
public final class RedactingStream implements AutoCloseable {
    private final Handle handle;

    RedactingStream(Handle handle) {
        this.handle = handle;
    }

    /** The redacted bytes of {@code piece} and those before it that no later one can change. */
    public byte[] push(byte[] piece) {
        Given.here(piece, "piece");
        return Json.there(
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_stream_push")
                                        .handle(handle)
                                        .bytes(piece)
                                        .answeredBytes()));
    }

    /** The rest of the redacted bytes. */
    public byte[] finish() {
        return Json.there(
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_stream_finish")
                                        .handle(handle)
                                        .answeredBytes()));
    }

    /** What each rule took out so far. */
    public Map<String, Integer> report() {
        return Redacted.report(
                PackageEngine.ENGINE.run(
                        frame -> frame.call("lunarlight_stream_report").handle(handle).read()));
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        handle.close();
    }
}
