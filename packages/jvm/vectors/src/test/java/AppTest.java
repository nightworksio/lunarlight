import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/** The program the documentation opens with, {@link App}, prints what its comment says. */
final class AppTest {
    @Test
    void theFirstProgramPrintsNoSecret() {
        PrintStream before = System.out;
        ByteArrayOutputStream printed = new ByteArrayOutputStream();
        System.setOut(new PrintStream(printed, true, StandardCharsets.UTF_8));
        try {
            App.main(new String[0]);
        } finally {
            System.setOut(before);
        }
        assertEquals(
                "login failed for [REDACTED]" + System.lineSeparator(),
                printed.toString(StandardCharsets.UTF_8));
    }
}
