package io.nightworks.lunarlight.egress;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.secret.Lent;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.function.Function;

/** Judges each connection by a policy, looking up each name through the application's resolver. */
public final class Egress implements AutoCloseable {
    private static final String RESOLVER = "resolver";

    private final Kept kept;

    /**
     * The judge of {@code policy}.
     *
     * @throws LunarlightException of kind {@code request} where one of its own addresses is none,
     *     and of kind {@code not_a_host} where one of its hosts is none
     */
    public Egress(Policy policy) {
        Given.here(policy, "policy");
        kept =
                FullEngine.keep(
                        frame ->
                                frame.call("lunarlight_egress_new")
                                        .json(policy.written())
                                        .made("lunarlight_egress_free"));
    }

    /**
     * The ranges a policy refuses as internal, in CIDR notation, for a firewall or a list that is
     * shown. An address is judged by {@link #dialing} and not by this list, as an IPv6 one that
     * carries an IPv4 one is judged by the IPv4 one.
     */
    public static List<String> internalRanges() {
        return Json.texts(FullEngine.run(frame -> frame.call("lunarlight_egress_ranges").read()));
    }

    /**
     * {@code dial} as the policy lets it be made.
     *
     * @throws LunarlightException of a kind such as {@code internal} where it does not, with what
     *     the resolver threw as its cause where a name could not be looked up; and of kind {@code
     *     misdirected} where it would take a secret to a host the secret is not bound to, with the
     *     {@code reason}, the {@code secret}'s name and the {@code host}
     */
    public Passed dialing(Dial dial, Resolver resolver) {
        Given.here(dial, "dial");
        Given.here(resolver, RESOLVER);
        Lent lent = dial.lent();
        return new Passed(
                asked(
                        frame ->
                                frame.call("lunarlight_egress_dialing")
                                        .handle(kept.in(frame))
                                        .json(dial.written())
                                        .pointers(lent.handles(frame)),
                        resolver));
    }

    /** {@code handshake} as the policy lets it be sent, refused as {@link #dialing} refuses. */
    public Opened opening(Handshake handshake, Resolver resolver) {
        Given.here(handshake, "handshake");
        Given.here(resolver, RESOLVER);
        Lent lent = new Lent();
        String written = Json.write(handshake.written(lent));
        return new Opened(
                asked(
                        frame ->
                                frame.call("lunarlight_egress_opening")
                                        .handle(kept.in(frame))
                                        .text(written)
                                        .pointers(lent.handles(frame)),
                        resolver),
                lent);
    }

    private static Answer asked(
            Function<Frame, Frame.Call> call, Resolver resolver) {
        List<IOException> failed = new ArrayList<>();
        try {
            String passed =
                    FullEngine.run(
                            frame ->
                                    call.apply(frame)
                                            .asking(asked -> answered(asked, resolver, failed)));
            return Answer.of(Json.read(passed));
        } catch (LunarlightException refused) {
            if (!failed.isEmpty() && refused.getCause() == null) {
                refused.initCause(failed.get(0));
            }
            throw refused;
        }
    }

    private static String answered(String asked, Resolver resolver, List<IOException> failed) {
        Answer question = Answer.asked(asked, RESOLVER, "addresses");
        try {
            List<String> addresses = new ArrayList<>(resolver.addresses(question.text("host")));
            return Json.write(Collections.singletonMap("ok", addresses));
        } catch (IOException refused) {
            failed.add(refused);
            return "{\"error\":\"unresolved\"}";
        }
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }
}
