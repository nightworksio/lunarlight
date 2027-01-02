package io.nightworks.lunarlight.http;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import org.jspecify.annotations.Nullable;

/**
 * Byte ranges (RFC 9110, section 14): a player that seeks and a download that goes on where it
 * stopped ask for the bytes from where they stand, and hold what came back to it.
 *
 * <p>A call is handed the one header it reads and no other, as one may be a credential.
 */
public final class Ranges {
    private Ranges() {}

    /**
     * The value of a {@code Range} that asks for {@code ranges}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where one ends
     *     before it starts or asks for no byte, or there are none or more than a header names
     */
    public static String write(ByteRange... ranges) {
        Given.here(ranges, "ranges");
        List<Object> written =
                Arrays.stream(ranges).map(ByteRange::written).collect(Collectors.toList());
        return PackageEngine.ENGINE.run(
                frame -> frame.call("lunarlight_http_write_range").json(written).answered());
    }

    /**
     * The ranges the value of a {@code Range} asks for.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code unit}, {@code malformed},
     *     {@code number}, {@code backwards} or {@code too_many}, with the byte it is {@code at}
     */
    public static List<ByteRange> read(String range) {
        Given.here(range, "range");
        return read("lunarlight_http_read_range", range).each("ranges", ByteRange::read);
    }

    /**
     * What the value of a {@code Content-Range} says.
     *
     * @throws io.nightworks.lunarlight.LunarlightException as {@link #read}, and of kind
     *     {@code beyond}
     */
    public static ContentRange readContentRange(String contentRange) {
        Given.here(contentRange, "contentRange");
        return new ContentRange(read("lunarlight_http_read_content_range", contentRange));
    }

    /**
     * How a server answers a request for a whole of {@code length} bytes.
     *
     * @param range the request's {@code Range}, or none where it has none
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where {@code
     *     length} is below nothing, as Java's own classes answer a length they do not know
     */
    public static RangeAnswer answer(String method, @Nullable String range, long length) {
        Given.here(method, "method");
        if (length < 0) {
            throw new LunarlightException(
                    LunarlightException.REQUEST, "a range is answered of a length that is known");
        }
        Map<String, Object> request = new LinkedHashMap<>();
        request.put("method", method);
        request.put("headers", headers("range", range));
        request.put("length", Long.toString(length));
        Answer answer = asked("lunarlight_http_answer_range", request);
        return new RangeAnswer(
                answer.count("status"),
                answer.textOrNone("content_range"),
                answer.orNone("part", ByteRange::part));
    }

    /**
     * Holds what came back to what was asked, before a byte of it is played or written: the part
     * the body is, or none where it is the whole.
     *
     * @param asked the value of the {@code Range} that was sent, of one range, or none
     * @param contentRange the answer's {@code Content-Range}, or none where it has none
     * @throws io.nightworks.lunarlight.LunarlightException where it is not what was asked for, of
     *     kind {@code partial}, {@code whole}, {@code unsatisfiable}, {@code status},
     *     {@code content_range} or {@code other_part}
     */
    public static @Nullable ContentRange received(
            @Nullable String asked, int status, @Nullable String contentRange) {
        Map<String, @Nullable Object> came = new LinkedHashMap<>();
        came.put("asked", asked);
        came.put("status", status);
        came.put("headers", headers("content-range", contentRange));
        Object received =
                PackageEngine.ENGINE.run(
                        frame -> frame.call("lunarlight_http_received_range").json(came).read());
        return "whole".equals(received) ? null : new ContentRange(Answer.of(received));
    }

    private static List<Object> headers(String name, @Nullable String value) {
        return value == null
                ? Collections.emptyList()
                : Collections.singletonList(Arrays.asList(name, value));
    }

    private static Answer read(String function, String field) {
        return Answer.of(PackageEngine.ENGINE.run(
                frame -> frame.call(function).text(field).read()));
    }

    private static Answer asked(String function, Object request) {
        return Answer.of(PackageEngine.ENGINE.run(
                frame -> frame.call(function).json(request).read()));
    }

    /** The position the engine wrote as its digits. */
    static Long position(Object digits) {
        try {
            return Long.parseUnsignedLong(Json.text(digits));
        } catch (NumberFormatException none) {
            throw Json.unread();
        }
    }
}
