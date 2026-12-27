package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;

/**
 * Which keys of a JSON value, a form or a line of settings hold a credential. Where several rules
 * hold one key, the first names it in the report. Each setter answers a copy.
 */
public final class Keys {
    /** No key, for a redactor that goes by shape and value alone. */
    public static final Keys NONE = new Keys(Collections.emptyList());

    /** The keys that name a credential, which ship. */
    public static final Keys CREDENTIALS = set("credentials");

    /** The keys that name what a person keeps private, such as a file's name, which ship. */
    public static final Keys PRIVATE_CONTENT = set("private_content");

    /** The keys a settings file names a credential by. */
    public static final Keys SETTINGS = set("settings");

    private final List<Map<String, Object>> pieces;

    private Keys(List<Map<String, Object>> pieces) {
        this.pieces = pieces;
    }

    private static Keys set(String name) {
        return new Keys(Collections.singletonList(Collections.singletonMap("set", name)));
    }

    private Keys with(String rule, String... words) {
        List<Object> listed = new ArrayList<>(Arrays.asList(words));
        return and(new Keys(Collections.singletonList(Collections.singletonMap(rule, listed))));
    }

    /** With every key of {@code names}, compared as a key is. */
    public Keys named(String... names) {
        Given.here(names, "names");
        return with("named", names);
    }

    /** With every key that holds one of {@code words}. */
    public Keys holding(String... words) {
        Given.here(words, "words");
        return with("holding", words);
    }

    /** With every key that ends with one of {@code endings}. */
    public Keys ending(String... endings) {
        Given.here(endings, "endings");
        return with("ending", endings);
    }

    /** With those of {@code others} after them. */
    public Keys and(Keys others) {
        Given.here(others, "others");
        List<Map<String, Object>> all = new ArrayList<>(pieces);
        all.addAll(others.pieces);
        return new Keys(all);
    }

    /**
     * Whether one of these keys is {@code name}: whether a name alone says that what is under it is
     * to be removed, before there is a value.
     */
    public boolean holds(String name) {
        Given.here(name, "name");
        return FullEngine.run(
                frame -> frame.call("lunarlight_redact_holds").json(pieces).text(name).holds());
    }

    /** The keys as the rules of another component write them, for the kit's own packages. */
    public List<Object> written() {
        return new ArrayList<>(pieces);
    }
}
