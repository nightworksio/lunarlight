package io.nightworks.lunarlight.hls;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * Every address a player might find in a text, whether or not it is a playlist: each line that is
 * no tag and no comment, and each {@code URI} of a tag, known or not, in quotes or not. One that is
 * the whole value of a tag names the tag and no attribute.
 *
 * <p>It is for a proxy whose player takes what {@link Playlist#read} refuses. It is a value: nothing
 * of it is held in the engine, so there is nothing to close, and any number of threads may read one.
 */
public final class EveryAddress {
    private final byte[] bytes;
    private final ReadOptions options;
    private final List<Address> addresses;

    private EveryAddress(byte[] bytes, ReadOptions options, List<Address> addresses) {
        this.bytes = bytes;
        this.options = options;
        this.addresses = addresses;
    }

    /**
     * Every address of the text {@code bytes} are, found with {@code options}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException for what bounds the work, such as {@code
     *     too_many_lines}, and of kind {@code encoding} where the bytes are not UTF-8
     */
    public static EveryAddress read(byte[] bytes, ReadOptions options) {
        Given.here(bytes, "bytes");
        Given.here(options, "options");
        byte[] own = bytes.clone();
        Lent lent = new Lent();
        String asked = Json.write(options.written(lent));
        Object read =
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_hls_every")
                                        .bytes(own)
                                        .text(asked)
                                        .pointers(lent.handles(frame))
                                        .read());
        List<Address> addresses = new ArrayList<>();
        for (Object item : Json.list(read)) {
            addresses.add(Playlist.address(item));
        }
        return new EveryAddress(own, options, Collections.unmodifiableList(addresses));
    }

    /**
     * The text written again, with every byte as it was but the addresses {@code replace} answers
     * another for, as {@link Playlist#rewrite} writes a playlist.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code bad_replacement} where a
     *     new address would not read back as itself
     */
    public String rewrite(Function<Address, @Nullable SecretText> replace) {
        Given.itself(replace, "replace");
        Lent lent = new Lent();
        String asked = Json.write(options.written(lent));
        // Asked before the engine is taken, so what answers may call the kit itself.
        List<@Nullable Object> replacing = Playlist.replacing(addresses, replace, lent);
        return PackageEngine.ENGINE.run(
                frame ->
                        frame.call("lunarlight_hls_rewrite_every")
                                .bytes(bytes)
                                .text(asked)
                                .json(replacing)
                                .pointers(lent.handles(frame))
                                .answered());
    }

    /** The addresses, in their order. */
    public List<Address> addresses() {
        return addresses;
    }

    /** How many there are, and none of them. */
    @Override
    public String toString() {
        return addresses.size() + " addresses";
    }
}
