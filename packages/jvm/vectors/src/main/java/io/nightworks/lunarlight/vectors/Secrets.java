package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.secret.Bound;
import io.nightworks.lunarlight.secret.Login;
import io.nightworks.lunarlight.secret.Misdirected;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretHeader;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.secret.SettingNames;
import io.nightworks.lunarlight.secret.Withholder;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.nio.charset.StandardCharsets;
import java.time.OffsetDateTime;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What {@code secret} answers its vectors. */
final class Secrets {
    private static final Withholder WORDED = Withholder.showing("(set, not shown)");

    private Secrets() {}

    static int all(Vectors vectors) {
        return vectors.answer("secret", "", Secrets::answer);
    }

    /** How the headers of {@code http} are shown, which this package has of it. */
    static int headers(Vectors vectors) {
        int shown = 0;
        for (String kind : Arrays.asList("drawn", "header", "lines", "names")) {
            shown += vectors.answer("http", "credential/" + kind + "/", Secrets::header);
        }
        return shown;
    }

    private static @Nullable Object header(Case one) {
        switch (one.part(1)) {
            case "drawn":
                String each = one.text("name");
                return Vectors.field(
                        "ok",
                        Json.each(
                                one.input.get("texts"),
                                text -> shown(each, SecretText.of(Json.text(text)))));
            case "header":
                SecretText value = SecretText.of(one.text("value"));
                String credential = Vectors.textOrNone(one.input.get("credential"));
                if (credential != null) {
                    String named = Vectors.textOrNone(one.input.get("named"));
                    Secret secret = Secret.of(credential);
                    value = value.and(named == null ? secret : secret.withName(named));
                }
                return Vectors.field("ok", shown(one.text("name"), value));
            case "lines":
                String name = one.text("name");
                List<SecretHeader> lines = new ArrayList<>();
                for (String line : Json.texts(one.input.get("lines"))) {
                    lines.add(SecretHeader.of(name, SecretText.of(line)));
                }
                List<String> values = new ArrayList<>();
                for (String line : SecretHeader.shown(lines)) {
                    values.add(line.substring(name.length() + 2));
                }
                return Vectors.field("ok", values);
            case "names":
                return Vectors.field(
                        "ok",
                        Json.each(
                                one.input.get("texts"),
                                text -> SecretHeader.withholds(Json.text(text))));
            default:
                throw new IllegalArgumentException("no such kind of case");
        }
    }

    /** What is shown after the name of a header. */
    private static String shown(String name, SecretText value) {
        return SecretHeader.of(name, value).toString().substring(name.length() + 2);
    }

    private static @Nullable Object answer(Case one) {
        switch (one.part(0)) {
            case "bound":
                return one.part(1).equals("read")
                        ? Vectors.told(Secrets::unread, () -> bound(one.input).hosts())
                        : Vectors.field("ok", sent(one));
            case "setting":
                boolean secret = SettingNames.isSecret(one.text("name"));
                return Vectors.field("ok", Vectors.field("secret", secret));
            case "withheld":
                return Vectors.field(
                        "ok", Json.each(one.input.get("lines"), line -> withheld(Json.text(line))));
            case "strict":
                return Vectors.field(
                        "ok", Json.each(one.input.get("strict"), line -> strictly(Json.text(line))));
            case "excerpt":
                int most = Json.count(one.input.get("most"));
                return Vectors.field("ok", Withholder.STANDARD.excerpt(one.text("said"), most));
            case "without-secrets":
                return Vectors.field("ok", without(one));
            case "whole":
                return Vectors.field("ok", whole(one));
            case "address":
                SecretText address = text(one.input.get("address"));
                return Vectors.field("ok", address.withoutCredentials());
            case "path":
                return Vectors.field("ok", path(one.text("path")));
            case "drawn":
                return Vectors.field(
                        "ok",
                        Json.each(
                                one.input.get("texts"),
                                drawn -> {
                                    String plain = Json.text(drawn);
                                    Map<String, @Nullable Object> shown =
                                            Vectors.field("path", path(plain));
                                    shown.put(
                                            "address", SecretText.of(plain).withoutCredentials());
                                    return shown;
                                }));
            case "repeated":
                return Vectors.field("ok", repeated(one));
            case "redaction":
                String name = Vectors.textOrNone(one.input.get("redaction"));
                Secret held = Secret.of("hunter2");
                return Vectors.field("ok", (name == null ? held : held.withName(name)).toString());
            case "expired":
                return Vectors.field("ok", Vectors.field("expired", expired(one)));
            case "same":
                byte[] presented = one.text("presented").getBytes(StandardCharsets.UTF_8);
                boolean matches = Secret.of(one.text("held")).matches(presented);
                return Vectors.field("ok", Vectors.field("matches", matches));
            default:
                throw new IllegalArgumentException("no such kind of case");
        }
    }

    private static Map<String, @Nullable Object> unread(LunarlightException refusal) {
        Map<String, @Nullable Object> why = Vectors.field("place", refusal.number("place"));
        why.put("reason", refusal.text("reason"));
        why.put("at", refusal.number("at"));
        return why;
    }

    private static Bound bound(Map<String, @Nullable Object> given) {
        Bound bound = Bound.to(Json.texts(given.get("hosts")).toArray(new String[0]));
        return Vectors.holds(given.get("plain")) ? bound.overPlain() : bound;
    }

    /** Why a bound secret is not sent, and whether its value shows in whatever is printed of it. */
    private static Object sent(Case one) {
        String value = one.text("value");
        Secret secret = secret(one.input);
        if (Vectors.holds(one.input.get("derived"))) {
            secret = secret.derived(value + "-derived");
        }
        String host = Vectors.textOrNone(one.input.get("host"));
        Misdirected refused = secret.misdirected(host, Vectors.holds(one.input.get("secure")));
        Map<String, @Nullable Object> why = null;
        if (refused != null) {
            why = Vectors.field("kind", Word.of(refused.kind()));
            why.put("secret", refused.secret());
            why.put("host", refused.host());
        }
        List<@Nullable Object> shown =
                Arrays.asList(secret, secret.bound(), secret.carried(), refused);
        Map<String, @Nullable Object> told = Vectors.field("refused", why);
        told.put("printed", shown.toString().contains(value));
        return told;
    }

    private static SecretText text(@Nullable Object pieces) {
        SecretText text = SecretText.of("");
        for (Object item : Json.list(pieces)) {
            Map<String, @Nullable Object> piece = Json.object(item);
            String plain = Vectors.textOrNone(piece.get("plain"));
            text = plain == null ? text.and(secret(piece)) : text.and(plain);
        }
        return text;
    }

    /** A secret of a value, with its name and each of its bindings, one after another. */
    private static Secret secret(Map<String, @Nullable Object> given) {
        Secret secret = Secret.of(Json.text(given.get("value")));
        String name = Vectors.textOrNone(given.get("name"));
        secret = name == null ? secret : secret.withName(name);
        if (given.get("bound") != null) {
            for (Object binding : Json.list(given.get("bound"))) {
                secret = secret.boundTo(bound(Json.object(binding)));
            }
        }
        return secret;
    }

    private static String path(String path) {
        return Withholder.STANDARD.pathWithoutCredentials(path);
    }

    /** How much is shown of a long text of each piece, alone and behind a long word. */
    private static Object repeated(Case one) {
        int bytes = Json.count(one.input.get("bytes"));
        String word = times(one.text("front"), bytes);
        return Json.each(
                one.input.get("repeated"),
                item -> {
                    String piece = Json.text(item);
                    String alone = times(piece, bytes / piece.length());
                    Map<String, @Nullable Object> shown = Vectors.field("alone", lengths(alone));
                    shown.put("behind", lengths(word + alone));
                    return shown;
                });
    }

    /** {@code piece} so many times: Android has no {@code repeat} before API 34. */
    private static String times(String piece, int count) {
        StringBuilder text = new StringBuilder(piece.length() * count);
        for (int at = 0; at < count; at++) {
            text.append(piece);
        }
        return text.toString();
    }

    private static Object lengths(String text) {
        Map<String, @Nullable Object> shown = Vectors.field("path", path(text).length());
        shown.put("address", SecretText.of("https://a/" + text).withoutCredentials().length());
        shown.put("withheld", Withholder.STANDARD.withheldText(text).length());
        return shown;
    }

    private static Object whole(Case one) {
        SecretText text = text(one.input.get("pieces"));
        String derived = Vectors.textOrNone(one.input.get("derived"));
        Secret made = derived == null ? text.whole() : text.derived(derived);
        Bound bound = made.bound();
        Map<String, @Nullable Object> hosts = null;
        if (bound != null) {
            hosts = Vectors.field("hosts", bound.hosts());
            hosts.put("plain", bound.takesPlain());
        }
        Map<String, @Nullable Object> told = Vectors.field("value", made.exposeText());
        told.put("name", made.name());
        told.put("bound", hosts);
        told.put("printed", made.toString().contains(made.exposeText()));
        return told;
    }

    private static Object withheld(String line) {
        Withholder rules = Withholder.STANDARD;
        Login login = Login.in(line);
        Map<String, @Nullable Object> shown = Vectors.field("withheld", rules.withheld(line));
        shown.put("text", rules.withheldText(line));
        shown.put("query", rules.withoutQuery(line));
        shown.put("credentials", rules.withoutCredentials(line));
        shown.put("none", rules.withheld(line, name -> false));
        shown.put("all", rules.withheld(line, name -> true));
        shown.put("secret", SettingNames.isSecret(line));
        shown.put(
                "login",
                login == null
                        ? null
                        : Arrays.asList(login.scheme(), login.exposeLogin(), login.rest()));
        shown.put("worded", WORDED.withheldText(line));
        shown.put("marker", isMarker(line));
        return shown;
    }

    private static Object strictly(String line) {
        Withholder rules = Withholder.STANDARD.strict();
        Map<String, @Nullable Object> shown = Vectors.field("withheld", rules.withheld(line));
        shown.put("all", rules.withheld(line, name -> true));
        shown.put("credentials", rules.withoutCredentials(line));
        shown.put("path", rules.pathWithoutCredentials(line));
        shown.put("worded", WORDED.strict().withheldText(line));
        return shown;
    }

    private static boolean isMarker(String text) {
        try {
            Withholder.showing(text);
            return true;
        } catch (LunarlightException blank) {
            return false;
        }
    }

    private static String without(Case one) {
        List<Secret> secrets =
                Json.each(
                        one.input.get("secrets"),
                        item -> secret(Json.object(item)));
        return Vectors.holds(one.input.get("named"))
                ? Secret.without(one.text("text"), secrets, Secret::toString)
                : Secret.without(one.text("text"), secrets);
    }

    private static boolean expired(Case one) {
        Secret secret = Secret.of("hunter2");
        String expires = Vectors.textOrNone(one.input.get("expires"));
        if (expires != null) {
            secret = secret.withExpires(OffsetDateTime.parse(expires).toInstant());
        }
        return secret.expiredAt(OffsetDateTime.parse(one.text("at")).toInstant());
    }
}
