package io.nightworks.lunarlight.cassette;

import io.nightworks.lunarlight.internal.Given;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * How a {@link Replay} plays a cassette back. A request is the one that was recorded where its
 * method, its URL and its body are the same. Each setter answers a copy.
 */
public final class ReplayRules {
    /** Each exchange answers once, in any order, and every one of them has to be asked for. */
    public static final ReplayRules STANDARD =
            new ReplayRules(
                    Collections.emptyList(), null, Collections.emptyList(), Collections.emptyMap());

    private final List<String> paths;
    private final @Nullable List<String> query;
    private final List<String> headers;
    private final Map<String, Object> flags;

    private ReplayRules(
            List<String> paths,
            @Nullable List<String> query,
            List<String> headers,
            Map<String, Object> flags) {
        this.paths = paths;
        this.query = query;
        this.headers = headers;
        this.flags = flags;
    }

    /** With a template two paths are the same for, such as {@code /notes/{id}}. */
    public ReplayRules path(String template) {
        Given.here(template, "template");
        List<String> more = new ArrayList<>(paths);
        more.add(template);
        return new ReplayRules(more, query, headers, flags);
    }

    /** With the keys the query is compared by, and no other. */
    public ReplayRules query(String... keys) {
        Given.here(keys, "keys");
        return new ReplayRules(paths, new ArrayList<>(Arrays.asList(keys)), headers, flags);
    }

    /** With a header that is compared as well. */
    public ReplayRules header(String name) {
        Given.here(name, "name");
        List<String> more = new ArrayList<>(headers);
        more.add(name);
        return new ReplayRules(paths, query, more, flags);
    }

    private ReplayRules flag(String name) {
        Map<String, Object> more = new LinkedHashMap<>(flags);
        more.put(name, true);
        return new ReplayRules(paths, query, headers, more);
    }

    /** With the last exchange that matches a request answering it again. */
    public ReplayRules repeating() {
        return flag("repeating");
    }

    /** With the exchanges asked for in the order they were recorded in. */
    public ReplayRules inOrder() {
        return flag("in_order");
    }

    /** With a request the cassette has no answer to let pass at {@link Replay#finish}. */
    public ReplayRules straysAnswered() {
        return flag("strays_answered");
    }

    Map<String, Object> written() {
        Map<String, Object> matching = new LinkedHashMap<>();
        matching.put("paths", paths);
        matching.put("headers", headers);
        if (query != null) {
            matching.put("query", query);
        }
        Map<String, Object> written = new LinkedHashMap<>(flags);
        written.put("matching", matching);
        return written;
    }
}
