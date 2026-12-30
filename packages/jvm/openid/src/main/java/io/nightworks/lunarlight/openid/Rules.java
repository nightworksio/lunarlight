package io.nightworks.lunarlight.openid;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * What a token is held to. What is left unsaid is the engine's own, and no rule names a time, so
 * one set of them holds every token. Each setter answers a copy.
 */
public final class Rules {
    private final Map<String, Object> written;

    private Rules(Map<String, Object> written) {
        this.written = written;
    }

    /** One of {@code issuers} issued it for one of {@code audiences}. */
    public static Rules of(Collection<String> issuers, Collection<String> audiences) {
        Given.here(issuers, "issuers");
        Given.here(audiences, "audiences");
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("issuers", new ArrayList<>(issuers));
        written.put("audiences", new ArrayList<>(audiences));
        return new Rules(written);
    }

    private Rules with(String name, Object value) {
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put(name, value);
        return new Rules(changed);
    }

    /** For a bearer token, which need not name whom it is about or when it was issued. */
    public Rules bearer() {
        return with("profile", "jwt");
    }

    /** With the party it was issued to, of several audiences. */
    public Rules party(String party) {
        Given.here(party, "party");
        return with("party", party);
    }

    /** With the nonce of the sign-in it answers. */
    public Rules nonce(Secret nonce) {
        Given.here(nonce, "nonce");
        return with("nonce", nonce);
    }

    /** With the access token that was issued with it. */
    public Rules accessToken(Secret token) {
        Given.here(token, "token");
        return with("access_token", token);
    }

    /** With the code that was issued with it. */
    public Rules code(Secret code) {
        Given.here(code, "code");
        return with("code", code);
    }

    /** With whether it must carry the hash of each of those. */
    public Rules requireHashes(boolean require) {
        return with("require_hashes", require);
    }

    /** With the only algorithms it may be signed with, as JWS names them. */
    public Rules algorithms(Collection<String> algorithms) {
        Given.here(algorithms, "algorithms");
        return with("algorithms", new ArrayList<>(algorithms));
    }

    /** With how far its times may be from now, in whole seconds. */
    public Rules leeway(Duration leeway) {
        Given.here(leeway, "leeway");
        return with("leeway", leeway.getSeconds());
    }

    /** With how long ago the user may have signed in, in whole seconds. */
    public Rules maxAge(Duration age) {
        Given.here(age, "age");
        return with("max_age", age.getSeconds());
    }

    /** With how long it may be valid for, in whole seconds. */
    public Rules lifetime(Duration lifetime) {
        Given.here(lifetime, "lifetime");
        return with("lifetime", lifetime.getSeconds());
    }

    /** With the fewest bits an RSA key may have. */
    public Rules fewestRsaBits(long bits) {
        return with("fewest_rsa_bits", bits);
    }

    /** With a pattern for each claim it must carry, such as {@code org/*}, by the claim's name. */
    public Rules claims(Map<String, String> claims) {
        Given.here(claims, "claims");
        return with("claims", new LinkedHashMap<>(claims));
    }

    /** The rules as the engine reads them, each secret placed in {@code lent}. */
    Map<String, Object> written(Lent lent) {
        Map<String, Object> request = new LinkedHashMap<>();
        written.forEach(
                (name, value) ->
                        request.put(
                                name,
                                value instanceof Secret ? lent.place((Secret) value) : value));
        return request;
    }
}
