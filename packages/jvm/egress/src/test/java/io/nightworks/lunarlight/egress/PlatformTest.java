package io.nightworks.lunarlight.egress;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.IOException;
import java.util.Collections;
import org.junit.jupiter.api.Test;

/** An address is read by the platform's own resolver as itself, and no server is asked for one. */
class PlatformTest {
    @Test
    void anAddressStandsForItself() throws IOException {
        for (String[] each :
                new String[][] {
                    {"192.0.2.1", "192.0.2.1"},
                    {"[2001:db8::1]", "2001:db8:0:0:0:0:0:1"},
                    {"::1", "0:0:0:0:0:0:0:1"},
                }) {
            assertEquals(
                    Collections.singletonList(each[1]), Resolver.PLATFORM.addresses(each[0]));
        }
    }
}
