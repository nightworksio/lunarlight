package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.hls.Playlist;
import io.nightworks.lunarlight.hls.ReadOptions;
import io.nightworks.lunarlight.http.ByteRange;
import io.nightworks.lunarlight.http.Ranges;
import io.nightworks.lunarlight.problem.Declared;
import io.nightworks.lunarlight.problem.Problem;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.schedule.Zone;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.webhook.Delivery;
import io.nightworks.lunarlight.webhook.Headers;
import io.nightworks.lunarlight.webhook.Key;
import io.nightworks.lunarlight.webhook.Scheme;
import io.nightworks.lunarlight.webhook.Signing;
import java.nio.charset.StandardCharsets;
import java.time.Clock;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.Arrays;
import java.util.Locale;
import java.util.Map;

/**
 * How long the calls an application makes each day take: the first of a process, and one once the
 * runtime has compiled what it runs. Each has a budget far above that, which only a runtime that
 * goes on interpreting the engine is past.
 */
public final class Pace {
    private static final int CALLS = 400;
    private static final long LONGEST = 4_000_000_000L;

    private static final Instant NOW = Instant.parse("2026-03-01T12:00:00Z");

    private static boolean slow;

    private Pace() {}

    /** Asks each, and says whether every one was within its budget. */
    public static void main(String[] arguments) {
        for (int kilobytes : new int[] {5, 50}) {
            byte[] playlist = playlist(kilobytes * 1000);
            asked("a playlist of " + kilobytes + " KB read", 20L * kilobytes, () -> {
                Playlist.read(playlist, ReadOptions.NONE);
            });
        }
        asked("a range header held to its answer", 10, () -> {
            Ranges.received(Ranges.write(ByteRange.from(500)), 206, "bytes 500-999/1000");
        });
        try (Zone zone = Zone.of(ZoneId.of("Europe/Amsterdam"))) {
            asked("a schedule's next time", 10, () -> zone.fires("30 2 * * *", NOW, 1));
        }
        try (Redactor redactor = new Redactor(Rules.STANDARD)) {
            String line = repeated("GET /orders took 12 ms; password=hunter2 for a user. ", 200);
            asked("a line of 200 bytes redacted", 60, () -> redactor.text(line));
        }
        Declared declared =
                Declared.of("SHOP-001", 503, "The shop is closed", "It opens at eight.")
                        .index("https://shop.example/errors");
        asked("a problem written", 10, () -> {
            Problem.of(declared, "The shop is closed.", "No order is taken.", "Ask at eight.")
                    .document();
        });
        byte[] body = repeated("{\"order\":1},", 10_000).getBytes(StandardCharsets.UTF_8);
        Key key = Key.of(Secret.of("whsec_aHVudGVyMmh1bnRlcjJodW50ZXIyaHVudGVyMg=="));
        Scheme scheme = Scheme.of("standard_webhooks");
        Headers headers = Headers.NONE;
        Map<String, String> signed = Signing.of(scheme, key, body, NOW).id("msg_1").headers();
        for (Map.Entry<String, String> header : signed.entrySet()) {
            headers = headers.and(header.getKey(), header.getValue());
        }
        Headers sent = headers;
        Clock clock = Clock.fixed(NOW, ZoneOffset.UTC);
        asked("a webhook of 10 KB verified", 30, () -> {
            Delivery.of(scheme, sent, body).key(key).clock(clock).verify().close();
        });
        System.out.println(slow ? "a call was past its budget" : "every call was in its budget");
    }

    private static void asked(String what, long budget, Runnable call) {
        long began = System.nanoTime();
        call.run();
        long first = System.nanoTime() - began;
        long[] took = new long[CALLS];
        int calls = 0;
        while (calls < CALLS && System.nanoTime() - began < LONGEST) {
            long from = System.nanoTime();
            call.run();
            took[calls++] = System.nanoTime() - from;
        }
        // The later half, by when what is run often is compiled.
        long[] later = Arrays.copyOfRange(took, calls / 2, calls);
        Arrays.sort(later);
        double warm = later.length == 0 ? first / 1e6 : later[later.length / 2] / 1e6;
        System.out.printf(
                Locale.ROOT,
                "%s: %.1f ms at first, %.2f ms after %d calls, of %d at most%n",
                what,
                first / 1e6,
                warm,
                calls,
                budget);
        slow |= warm > budget;
    }

    private static byte[] playlist(int bytes) {
        String text =
                "#EXTM3U\n#EXT-X-TARGETDURATION:6\n"
                        + repeated("#EXTINF:6.0,\nsegment-of-the-stream-0001.ts\n", bytes)
                        + "#EXT-X-ENDLIST\n";
        return text.getBytes(StandardCharsets.UTF_8);
    }

    private static String repeated(String part, int length) {
        StringBuilder text = new StringBuilder(length + part.length());
        while (text.length() < length) {
            text.append(part);
        }
        return text.toString();
    }
}
