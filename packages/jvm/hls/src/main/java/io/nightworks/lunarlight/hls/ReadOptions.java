package io.nightworks.lunarlight.hls;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/** What a playlist is read with. Each setter answers a copy, so one may be shared and changed. */
public final class ReadOptions {
    /** An address to resolve against none, no variables, and the reader's own limits. */
    public static final ReadOptions NONE =
            new ReadOptions(null, Collections.emptyMap(), Collections.emptyMap());

    private final @Nullable SecretText address;
    private final Map<String, String> imported;
    private final Map<String, Integer> limits;

    private ReadOptions(
            @Nullable SecretText address,
            Map<String, String> imported,
            Map<String, Integer> limits) {
        this.address = address;
        this.imported = imported;
        this.limits = limits;
    }

    /**
     * With where the playlist was fetched from, which each relative address in it is resolved
     * against. A signed one carries a credential, so it is a text that may.
     */
    public ReadOptions address(SecretText address) {
        Given.here(address, "address");
        return new ReadOptions(Objects.requireNonNull(address), imported, limits);
    }

    /** With the variables of the multivariant playlist it was reached from. */
    public ReadOptions imported(Map<String, String> variables) {
        Given.here(variables, "variables");
        return new ReadOptions(address, new LinkedHashMap<>(variables), limits);
    }

    /** With the most bytes a playlist may have. */
    public ReadOptions mostBytes(int bytes) {
        return limited("bytes", bytes);
    }

    /** With the most lines a playlist may have. */
    public ReadOptions mostLines(int lines) {
        return limited("lines", lines);
    }

    /** With the most bytes every variable's value, written out, may come to. */
    public ReadOptions mostExpanded(int bytes) {
        return limited("expanded", bytes);
    }

    private ReadOptions limited(String name, int most) {
        Map<String, Integer> changed = new LinkedHashMap<>(limits);
        changed.put(name, most);
        return new ReadOptions(address, imported, changed);
    }

    /** The options as the engine reads them, their secrets lent through {@code lent}. */
    Map<String, Object> written(Lent lent) {
        Map<String, Object> written = new LinkedHashMap<>();
        if (address != null) {
            written.put("address", lent.pieces(address));
        }
        List<Object> variables = new ArrayList<>();
        for (Map.Entry<String, String> variable : imported.entrySet()) {
            variables.add(Arrays.asList(variable.getKey(), variable.getValue()));
        }
        written.put("imported", variables);
        written.put("limits", limits);
        return written;
    }
}
