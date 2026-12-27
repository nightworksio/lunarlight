package io.nightworks.lunarlight.egress;

import java.io.IOException;
import java.net.InetAddress;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;

/** Answers what a host stands for. It may block, and may call this package itself. */
@FunctionalInterface
public interface Resolver {
    /** The platform's own, which asks the system's name servers. */
    Resolver PLATFORM =
            host -> {
                List<String> addresses = new ArrayList<>();
                for (InetAddress address : InetAddress.getAllByName(host)) {
                    // An IPv6 one of a link says which link after a percent sign.
                    String[] written = address.getHostAddress().split("%", 2);
                    addresses.add(written[0]);
                }
                return addresses;
            };

    /**
     * Every address {@code host} stands for, and none where it stands for nothing.
     *
     * @throws IOException where it could not be looked up, which refuses the connection as {@code
     *     unresolved} and is the refusal's cause
     */
    Collection<String> addresses(String host) throws IOException;
}
