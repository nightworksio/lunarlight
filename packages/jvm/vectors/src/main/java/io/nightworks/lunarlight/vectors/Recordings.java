package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.UnansweredException;
import io.nightworks.lunarlight.cassette.Cassette;
import io.nightworks.lunarlight.cassette.Replay;
import io.nightworks.lunarlight.cassette.ReplayRules;
import io.nightworks.lunarlight.cassette.Request;
import io.nightworks.lunarlight.cassette.Response;
import io.nightworks.lunarlight.cassette.Scrub;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.redact.Shape;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What {@code cassette} answers its vectors: each cassette read, played back or scrubbed. */
final class Recordings {
    private Recordings() {}

    static int all(Vectors vectors) {
        return vectors.answer(
                "cassette", "", one -> Vectors.told(Recordings::meant, () -> answer(one)));
    }

    private static Map<String, @Nullable Object> meant(LunarlightException refused) {
        String meant = refused.text("meant");
        return meant == null ? Collections.emptyMap() : Vectors.field("meant", meant);
    }

    private static @Nullable Object answer(Case one) {
        boolean filed = one.input.get("file") != null;
        String text =
                filed
                        ? new String(one.file(), StandardCharsets.UTF_8)
                        : Json.write(one.input.get("cassette"));
        Object limits = one.input.get("limits");
        try (Cassette cassette =
                limits == null
                        ? Cassette.parse(text)
                        : Cassette.parse(text, Json.count(Json.object(limits).get("bytes")))) {
            if (filed && limits == null && !cassette.written().equals(text)) {
                throw new IllegalStateException("the file is written again otherwise");
            }
            if (one.input.get("requests") != null) {
                return replayed(one.input, cassette);
            }
            Object scrub = one.input.get("scrub");
            if (scrub != null) {
                try (Cassette scrubbed = cassette.scrubbed(scrub(Json.object(scrub)))) {
                    return scrubbed.exchanges();
                }
            }
            return cassette.exchanges();
        }
    }

    private static Scrub scrub(Map<String, @Nullable Object> given) {
        Scrub scrub = Scrub.STANDARD;
        if (given.get("shapes") != null) {
            List<Shape> shapes = new ArrayList<>(Shape.standard());
            for (Object item : Json.list(given.get("shapes"))) {
                Map<String, @Nullable Object> shape = Json.object(item);
                String name = Json.text(shape.get("name"));
                String after = Vectors.textOrNone(shape.get("after"));
                shapes.add(
                        after == null
                                ? Shape.of(
                                        name,
                                        Json.text(shape.get("pattern")),
                                        Collections.emptyList(),
                                        null)
                                : Shape.segmentAfter(name, after));
            }
            scrub = scrub.shapes(shapes);
        }
        for (String secret : texts(given.get("knowing"))) {
            scrub = scrub.knowing(Secret.of(secret));
        }
        if (given.get("replacing") != null) {
            for (Object item : Json.list(given.get("replacing"))) {
                List<String> pair = Json.pair(item);
                scrub = scrub.replacing(Secret.of(pair.get(0)), pair.get(1));
            }
        }
        if (given.get("renumbering") != null) {
            Map<String, @Nullable Object> ids = Json.object(given.get("renumbering"));
            scrub =
                    scrub.renumbering(
                            Json.count(ids.get("fewest")),
                            Json.count(ids.get("most")),
                            Json.whole(ids.get("first")));
        }
        scrub = scrub.keeping(texts(given.get("keeping")).toArray(new String[0]));
        scrub = scrub.showing(texts(given.get("showing")).toArray(new String[0]));
        if (given.get("at_most") != null) {
            scrub = scrub.longestBody(Json.count(given.get("at_most")));
        }
        return scrub;
    }

    private static ReplayRules rules(Map<String, @Nullable Object> given) {
        ReplayRules rules = ReplayRules.STANDARD;
        if (given.get("matching") != null) {
            Map<String, @Nullable Object> matching = Json.object(given.get("matching"));
            for (String path : texts(matching.get("paths"))) {
                rules = rules.path(path);
            }
            for (String header : texts(matching.get("headers"))) {
                rules = rules.header(header);
            }
            if (matching.get("query") != null) {
                rules = rules.query(texts(matching.get("query")).toArray(new String[0]));
            }
        }
        rules = Vectors.holds(given.get("repeating")) ? rules.repeating() : rules;
        return Vectors.holds(given.get("in_order")) ? rules.inOrder() : rules;
    }

    private static List<String> texts(@Nullable Object listed) {
        return listed == null ? Collections.emptyList() : Json.texts(listed);
    }

    private static Request request(Map<String, @Nullable Object> asked) {
        SecretText url = SecretText.of(Json.text(asked.get("url")));
        Request request = Request.of(Json.text(asked.get("method")), url);
        if (asked.get("headers") != null) {
            for (List<String> header : Json.each(asked.get("headers"), Json::pair)) {
                request = request.header(header.get(0), SecretText.of(header.get(1)));
            }
        }
        String body = Vectors.textOrNone(asked.get("body"));
        return body == null ? request : request.body(body.getBytes(StandardCharsets.UTF_8));
    }

    private static Object replayed(Map<String, @Nullable Object> given, Cassette cassette) {
        try (Replay replay = new Replay(cassette, rules(given))) {
            List<@Nullable Object> answers = new ArrayList<>();
            int unmatched = 0;
            for (Object item : Json.list(given.get("requests"))) {
                Object answer;
                try {
                    answer = shown(replay.send(request(Json.object(item))));
                } catch (UnansweredException failure) {
                    answer = Vectors.field("failure", Word.of(failure.why()));
                }
                int now = strayed(replay, "unmatched").size();
                answers.add(now > unmatched ? null : answer);
                unmatched = now;
            }
            List<@Nullable Object> unused = new ArrayList<>();
            for (Object item : strayed(replay, "unused")) {
                unused.add(Json.object(item).get("place"));
            }
            Map<String, @Nullable Object> shown = Vectors.field("answers", answers);
            shown.put("unmatched", unmatched);
            shown.put("unused", unused);
            return shown;
        }
    }

    private static Object shown(Response response) {
        List<Object> headers = new ArrayList<>();
        for (Map.Entry<String, String> header : response.headers()) {
            headers.add(Arrays.asList(header.getKey(), header.getValue()));
        }
        byte[] body = response.body();
        Map<String, @Nullable Object> shown = new LinkedHashMap<>();
        shown.put("status", response.status());
        shown.put("headers", headers);
        shown.put("body", body == null ? null : new String(body, StandardCharsets.UTF_8));
        return shown;
    }

    /** What strayed so far, which a replay says as it is finished, and may be asked again. */
    private static List<@Nullable Object> strayed(Replay replay, String what) {
        try {
            replay.finish();
            return Collections.emptyList();
        } catch (LunarlightException strayed) {
            if (!strayed.kind().equals("strayed")) {
                throw strayed;
            }
            return Json.list(strayed.detail().get(what));
        }
    }
}
