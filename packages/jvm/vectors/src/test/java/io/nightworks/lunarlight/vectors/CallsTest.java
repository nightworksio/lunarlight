package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.hls.Playlist;
import io.nightworks.lunarlight.hls.ReadOptions;
import io.nightworks.lunarlight.http.ByteRange;
import io.nightworks.lunarlight.http.Ranges;
import io.nightworks.lunarlight.redact.Spellings;
import io.nightworks.lunarlight.schedule.Interval;
import io.nightworks.lunarlight.schedule.Zone;
import io.nightworks.lunarlight.secret.Login;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.webhook.Delivery;
import io.nightworks.lunarlight.webhook.Headers;
import io.nightworks.lunarlight.webhook.Key;
import io.nightworks.lunarlight.webhook.Scheme;
import io.nightworks.lunarlight.webhook.Seen;
import io.nightworks.lunarlight.webhook.Signing;
import io.nightworks.lunarlight.webhook.Verified;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.NotSerializableException;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.nio.charset.StandardCharsets;
import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.LocalDateTime;
import java.time.Month;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.zone.ZoneOffsetTransition;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import org.junit.jupiter.api.Test;

/** What no vector asks: what a secret shows, what a closed zone answers, and many threads. */
class CallsTest {
    private static final String VALUE = "hunter2";

    private static final byte[] PLAYLIST =
            "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\na.ts\n#EXTINF:4,\nb.ts\n"
                    .getBytes(StandardCharsets.UTF_8);

    @Test
    void aSpellingGoesWhereItsSecretMayForAsLongAsItMay() {
        Secret held =
                Secret.named("PIN", "a b")
                        .onlyTo("api.example.com")
                        .withExpires(Instant.parse("2027-01-01T00:00:00Z"));
        List<Secret> spelled = new ArrayList<>(Spellings.of(held));
        spelled.addAll(Spellings.inEitherCase(held));
        assertFalse(spelled.isEmpty());
        for (Secret spelling : spelled) {
            assertEquals("PIN", spelling.name());
            assertEquals(held.bound(), spelling.bound());
            assertEquals(held.expires(), spelling.expires());
        }
        assertEquals("YSBi", Spellings.spelled("a b", "base64"));
    }

    @Test
    void nothingPrintsASecret() {
        Secret bare = Secret.of(VALUE);
        Secret named = bare.withName("cdn");
        assertEquals("[REDACTED]", bare.toString());
        assertEquals("[REDACTED:cdn]", String.valueOf(named));
        SecretText address = SecretText.of("https://media.example/a.m3u8?sig=").and(named);
        assertEquals("https://media.example/a.m3u8?sig=[REDACTED:cdn]", address.toString());
        assertEquals("https://media.example/a.m3u8?sig=" + VALUE, address.expose());
        assertNotEquals(bare, named);
        assertEquals(bare, Secret.of(VALUE));
        assertTrue(named.matches(bare.expose()));
        assertFalse(named.matches(named.toString().getBytes(StandardCharsets.UTF_8)));
        assertNotEquals(bare, Secret.of("hunter3"));
        assertEquals(bare.hashCode(), Secret.of("another").hashCode());
    }

    @Test
    void aSecretIsEqualOnlyToOneThatExpiresAndGoesWhereItDoes() {
        Secret bare = Secret.of(VALUE);
        Instant at = Instant.parse("2027-01-15T08:00:00Z");
        assertEquals(bare.withExpires(at), Secret.of(VALUE).withExpires(at));
        assertNotEquals(bare, bare.withExpires(at));
        assertNotEquals(bare.withExpires(at), bare);
        assertNotEquals(bare.withExpires(at), bare.withExpires(at.plusSeconds(1)));
        assertNotEquals(bare, bare.onlyTo("a.example"));
        assertNotEquals(bare.onlyTo("a.example"), bare);
    }

    @Test
    void aSecretIsNamedAndComparedByTheNamesEveryLanguageHas() {
        Secret named = Secret.named("cdn", VALUE);
        assertEquals("[REDACTED:cdn]", named.toString());
        assertTrue(named.sameAs(Secret.of(VALUE).withName("cdn")));
        assertTrue(named.sameAs(Secret.named("cdn", VALUE.getBytes(StandardCharsets.UTF_8))));
        assertEquals("[REDACTED:cdn]", Secret.named("cdn", new byte[] {1}).toString());
        assertFalse(named.sameAs(Secret.named("cdn", "hunter3")));
        assertFalse(named.sameAs(Secret.named("other", VALUE)));
        assertFalse(named.sameAs(Secret.named("cdn", VALUE).onlyTo("media.example")));
        Instant at = Instant.parse("2026-01-01T00:00:00Z");
        Secret expiring = named.withExpires(at);
        assertEquals(at, expiring.expires());
        assertFalse(named.sameAs(expiring));
        assertTrue(expiring.sameAs(Secret.named("cdn", VALUE).withExpires(at)));
        assertEquals(expiring, Secret.named("cdn", VALUE).withExpires(at));
        assertNotEquals(named, VALUE);
    }

    @Test
    void aLoginIsPrintedWithNothingOfItsAddressThatIsACredential() {
        Login login = Login.in("postgres://app:hunter2@db/app?sslpassword=hunter2");
        assertEquals("postgres://[REDACTED]@db/app?[REDACTED]", String.valueOf(login));
    }

    @Test
    void aStoreThatFailsRefusesTheDeliveryAndIsTheCause() {
        byte[] body = "{}".getBytes(StandardCharsets.UTF_8);
        Key key = Key.of(Secret.of("whsec_aHVudGVyMmh1bnRlcjJodW50ZXIyaHVudGVyMg=="));
        Scheme scheme = Scheme.of("standard_webhooks");
        Instant now = Instant.parse("2026-03-01T12:00:00Z");
        Headers headers = Headers.NONE;
        Map<String, String> signed = Signing.of(scheme, key, body, now).id("msg_1").headers();
        for (Map.Entry<String, String> header : signed.entrySet()) {
            headers = headers.and(header.getKey(), header.getValue());
        }
        Clock clock = Clock.fixed(now, ZoneOffset.UTC);
        try (Verified verified =
                Delivery.of(scheme, headers, body).key(key).clock(clock).verify()) {
            Exception down = new IOException("down");
            Seen<Exception> failing =
                    new Seen<Exception>() {
                        @Override
                        public boolean insert(String id, Instant until) throws Exception {
                            throw down;
                        }

                        @Override
                        public void release(String id) throws Exception {
                            throw down;
                        }
                    };
            LunarlightException unkept =
                    assertThrows(LunarlightException.class, () -> verified.once(failing, now));
            assertEquals("unkept", unkept.kind());
            assertEquals(down, unkept.getCause());
            assertEquals(
                    "unkept",
                    assertThrows(LunarlightException.class, () -> verified.release(failing))
                            .kind());
        }
    }

    @Test
    void aSecretIsNotSerialised() throws IOException {
        Object secret = Secret.of(VALUE);
        assertFalse(secret instanceof Serializable);
        try (ObjectOutputStream out = new ObjectOutputStream(new ByteArrayOutputStream())) {
            assertThrows(NotSerializableException.class, () -> out.writeObject(secret));
        }
    }

    @Test
    void whatIsExposedIsACopy() {
        Secret secret = Secret.of(VALUE);
        secret.expose()[0] = 0;
        assertEquals(VALUE, secret.exposeText());
    }

    @Test
    void aSignedAddressReplacesOneOfTwo() {
        SecretText from =
                SecretText.of("https://media.example/main.m3u8?sig=").and(Secret.of(VALUE));
        Playlist playlist = Playlist.read(PLAYLIST, ReadOptions.NONE.address(from));
        assertEquals("https://media.example/a.ts", playlist.addresses().get(0).resolved());
        SecretText signed = SecretText.of("b.ts?sig=").and(Secret.of(VALUE));
        String written =
                playlist.rewrite(address -> address.written().equals("b.ts") ? signed : null);
        assertTrue(written.endsWith("a.ts\n#EXTINF:4,\nb.ts?sig=" + VALUE + "\n"), written);
        assertFalse(playlist.addresses().toString().contains("a.ts"));
    }

    @Test
    void aRefusalSaysItsKindAndQuotesNothing() {
        byte[] none = VALUE.getBytes(StandardCharsets.UTF_8);
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class, () -> Playlist.read(none, ReadOptions.NONE));
        assertEquals("not_a_playlist", refused.kind());
        assertEquals(1L, refused.number("line"));
        assertNull(refused.number("nothing"));
        assertFalse(refused.toString().contains(VALUE));
    }

    @Test
    void aPositionPastALongIsWhole() {
        assertEquals("bytes=0-18446744073709551614", Ranges.write(ByteRange.of(0, -2)));
        assertEquals(-2L, Ranges.read("bytes=18446744073709551614-").get(0).first());
        assertNull(Ranges.received(null, 200, null));
    }

    @Test
    void aZoneThatIsClosedAnswersNothing() {
        Zone zone = Zone.of(ZoneOffset.UTC);
        Instant noon = Instant.parse("2026-03-01T12:00:00Z");
        assertTrue(zone.isQuiet("11:00-13:00", noon));
        assertFalse(zone.isQuiet("13:00-15:00", noon));
        zone.close();
        zone.close();
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class,
                        () -> zone.quiet("11:00-13:00", Collections.singletonList(noon)));
        assertEquals(LunarlightException.REQUEST, refused.kind());
        assertThrows(LunarlightException.class, () -> Zone.ofFile(new byte[] {1}));
    }

    @Test
    void aTimeOnAWallClockIsOfAYearOfFourDigits() {
        try (Zone zone = Zone.of(ZoneOffset.UTC)) {
            LocalDateTime first = LocalDateTime.of(1, 1, 1, 0, 0);
            assertEquals(Instant.parse("0001-01-01T00:00:00Z"), zone.instant(first, Zone.Gap.JUMP));
            for (int year : new int[] {-10000, -1, 10000}) {
                LunarlightException refused =
                        assertThrows(
                                LunarlightException.class,
                                () -> zone.instant(first.withYear(year), Zone.Gap.JUMP));
                assertEquals(LunarlightException.REQUEST, refused.kind());
            }
        }
    }

    /**
     * Every zone the platform has is written as a file the engine reads the same time from: at
     * noon of each month, and to the second around each change of its offset, in years its changes
     * are listed for and in years its rules alone tell.
     */
    @Test
    void everyZoneOfThePlatformIsReadAsThePlatformReadsIt() {
        List<String> wrong = new ArrayList<>();
        for (String id : ZoneId.getAvailableZoneIds()) {
            ZoneId platform = ZoneId.of(id);
            try (Zone zone = Zone.of(platform)) {
                for (int year : new int[] {1950, 2026, 2060, 2400}) {
                    for (int month = 1; month <= 12; month++) {
                        LocalDateTime noon = LocalDateTime.of(year, month, 15, 12, 0);
                        read(zone, noon, noon.atZone(platform).toInstant(), id, wrong);
                    }
                    changes(zone, platform, year, wrong);
                }
            }
        }
        assertEquals(Collections.emptyList(), wrong);
    }

    private static void changes(Zone zone, ZoneId platform, int year, List<String> wrong) {
        Instant from = LocalDateTime.of(year, Month.JANUARY, 1, 0, 0).toInstant(ZoneOffset.UTC);
        Instant to = from.plus(Duration.ofDays(366));
        ZoneOffsetTransition change = platform.getRules().nextTransition(from);
        while (change != null && change.getInstant().isBefore(to)) {
            Instant at = change.getInstant();
            LocalDateTime before = change.getDateTimeBefore();
            String id = platform.getId();
            read(zone, before.minusSeconds(1), at.minusSeconds(1), id, wrong);
            if (change.isGap()) {
                read(zone, change.getDateTimeAfter(), at, id, wrong);
            } else {
                // The first time after the hour that is there twice.
                read(zone, before, at.minus(change.getDuration()), id, wrong);
            }
            change = platform.getRules().nextTransition(at);
        }
    }

    private static void read(
            Zone zone, LocalDateTime wall, Instant expected, String id, List<String> wrong) {
        Instant at = zone.instant(wall, Zone.Gap.JUMP);
        if (!expected.equals(at)) {
            wrong.add(id + " " + wall + " is read as " + at + " and not " + expected);
        }
    }

    @Test
    void asManyInstantsAsOneCallAnswersAreAnsweredAndNoMore() {
        try (Zone zone = Zone.of(ZoneOffset.UTC)) {
            Instant from = Instant.parse("2026-03-01T12:00:00Z");
            assertEquals(Zone.MOST_FIRES, zone.fires("* * * * *", from, Zone.MOST_FIRES).size());
            LunarlightException refused =
                    assertThrows(
                            LunarlightException.class,
                            () -> zone.fires("* * * * *", from, Zone.MOST_FIRES + 1));
            assertEquals(LunarlightException.REQUEST, refused.kind());
        }
    }

    @Test
    void anIntervalIsAMinuteToAYear() {
        for (int minutes : new int[] {Integer.MIN_VALUE, -1, 0, Interval.MOST_MINUTES + 1}) {
            LunarlightException refused =
                    assertThrows(
                            LunarlightException.class, () -> Interval.ofMinutes(minutes));
            assertEquals("interval", refused.kind());
        }
        Interval year = Interval.ofMinutes(Interval.MOST_MINUTES);
        assertEquals(Interval.MOST_MINUTES, year.minutes());
        assertEquals("525600 minutes", year.toString());
        assertEquals(year, Interval.ofMinutes(Interval.MOST_MINUTES));
        assertEquals(year.hashCode(), Interval.ofMinutes(Interval.MOST_MINUTES).hashCode());
        assertNotEquals(year, Interval.ofMinutes(1));
        assertNotEquals(year.hashCode(), Interval.ofMinutes(1).hashCode());
        assertNull(year.next(Instant.parse("9999-12-30T00:00:00Z")));
    }

    @Test
    void aLengthThatIsNotKnownIsRefused() {
        assertThrows(LunarlightException.class, () -> Ranges.answer("GET", "bytes=0-1", -1));
    }

    @Test
    void manyThreadsCallAtOnce() throws InterruptedException, ExecutionException {
        ExecutorService threads = Executors.newFixedThreadPool(8);
        try {
            List<Callable<String>> calls = new ArrayList<>();
            for (int first = 0; first < 200; first++) {
                long from = first;
                calls.add(() -> Ranges.write(ByteRange.from(from)));
            }
            int first = 0;
            for (Future<String> written : threads.invokeAll(calls)) {
                assertEquals("bytes=" + first + "-", written.get());
                first++;
            }
        } finally {
            threads.shutdown();
        }
    }
}
