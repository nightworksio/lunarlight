package io.nightworks.lunarlight.hls;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.PhoneEngine;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * An HLS playlist (RFC 8216), read within limits, with every address in it found and resolved.
 *
 * <p>It is a value: nothing of it is held in the engine, so there is nothing to close, and any
 * number of threads may read one.
 */
public final class Playlist {
    private final byte[] bytes;
    private final ReadOptions options;
    private final Kind kind;
    private final @Nullable String version;
    private final List<Tag> tags;
    private final List<Address> addresses;
    private final List<Skipped> skipped;
    private final Map<String, String> variables;

    private Playlist(byte[] bytes, ReadOptions options, Answer read) {
        this.bytes = bytes;
        this.options = options;
        kind = read.word("kind", Kind.values());
        version = read.textOrNone("version");
        tags = read.each("tags", Playlist::tag);
        addresses = read.each("addresses", Playlist::address);
        skipped = read.each("skipped", Playlist::skipped);
        variables = read.read("variables", Playlist::pairs);
    }

    /**
     * The playlist {@code bytes} are, read with {@code options}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where it is no playlist the reader
     *     takes, of a kind such as {@code not_a_playlist}, with the {@code line} it is about and
     *     the byte it is {@code at}
     */
    public static Playlist read(byte[] bytes, ReadOptions options) {
        Given.here(bytes, "bytes");
        Given.here(options, "options");
        byte[] own = bytes.clone();
        Lent lent = new Lent();
        String asked = Json.write(options.written(lent));
        Object read =
                PhoneEngine.run(
                        frame ->
                                frame.call("lunarlight_hls_read")
                                        .bytes(own)
                                        .text(asked)
                                        .pointers(lent.handles(frame))
                                        .read());
        return new Playlist(own, options, Answer.of(read));
    }

    /**
     * The playlist written again, with every byte as it was but the addresses {@code replace}
     * answers another for. It is asked of each address once, in their order, and answers {@code
     * null} for one that is kept.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code bad_replacement} where a
     *     new address would not read back as itself
     */
    public String rewrite(Function<Address, @Nullable SecretText> replace) {
        Given.itself(replace, "replace");
        Lent lent = new Lent();
        String asked = Json.write(options.written(lent));
        // Asked before the engine is taken, so what answers may call the kit itself.
        List<@Nullable Object> replacing = replacing(replace, lent);
        return PhoneEngine.run(
                frame ->
                        frame.call("lunarlight_hls_rewrite")
                                .bytes(bytes)
                                .text(asked)
                                .json(replacing)
                                .pointers(lent.handles(frame))
                                .answered());
    }

    /** What stands in for each address, or none for one that is kept. */
    private List<@Nullable Object> replacing(
            Function<Address, @Nullable SecretText> replace, Lent lent) {
        List<@Nullable Object> replacing = new ArrayList<>();
        for (Address address : addresses) {
            SecretText with = replace.apply(address);
            replacing.add(with == null ? null : lent.pieces(with));
        }
        return replacing;
    }

    /** Whether it lists segments or variants. */
    public Kind kind() {
        return kind;
    }

    /** The digits of its {@code EXT-X-VERSION}, where it has one. */
    public @Nullable String version() {
        return version;
    }

    /** Its tags, in their order. */
    public List<Tag> tags() {
        return tags;
    }

    /** Its addresses, in their order. */
    public List<Address> addresses() {
        return addresses;
    }

    /** The lines the reader passed over. */
    public List<Skipped> skipped() {
        return skipped;
    }

    /** The variables it defines. */
    public Map<String, String> variables() {
        return variables;
    }

    /** What it is and how much it holds, and none of its addresses. */
    @Override
    public String toString() {
        return kind + " playlist of " + addresses.size() + " addresses";
    }

    /** What a playlist lists. */
    public enum Kind {
        /** Segments. */
        MEDIA,
        /** Variants, each with a playlist of its own. */
        MULTIVARIANT,
        /**
         * Neither that a line says: an empty playlist of either kind, whose kind the caller
         * decides.
         */
        EITHER
    }

    private static Skipped skipped(@Nullable Object item) {
        Answer read = Answer.of(item);
        return new Skipped(read.count("line"), read.text("reason"));
    }

    private static Tag tag(@Nullable Object item) {
        Answer read = Answer.of(item);
        return new Tag(
                read.count("line"),
                read.text("name"),
                read.textOrNone("value"),
                read.read("attributes", Playlist::pairs));
    }

    private static Address address(@Nullable Object item) {
        Answer read = Answer.of(item);
        return new Address(
                read.count("line"),
                read.word("role", Address.Role.values()),
                read.textOrNone("tag"),
                read.textOrNone("attribute"),
                read.text("written"),
                read.text("reference"),
                read.textOrNone("resolved"));
    }

    // The reader refuses an attribute and a variable named twice, so a map holds every one.
    private static Map<String, String> pairs(@Nullable Object items) {
        Map<String, String> all = new LinkedHashMap<>();
        for (Object item : Json.list(items)) {
            List<String> pair = Json.pair(item);
            all.put(pair.get(0), pair.get(1));
        }
        return Collections.unmodifiableMap(all);
    }
}
