import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.secret.Secret;

public final class App {
    public static void main(String[] arguments) {
        Secret password = Secret.of("hunter2");
        try (Redactor redactor = new Redactor(Rules.STANDARD.known(password))) {
            // login failed for [REDACTED]
            System.out.println(redactor.text("login failed for hunter2").text());
        }
    }
}
