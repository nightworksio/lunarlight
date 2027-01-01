package io.nightworks.lunarlight.secret;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;

/**
 * What the keys of a vendor open with, the characters beside letters and digits that may follow,
 * and how many follow at the least: those make a key of it, though they read as words. Fewer are
 * the rest of a name, as in {@code hf_transfer}.
 */
final class Prefix {
    static final List<Prefix> ALL =
            Collections.unmodifiableList(
                    Arrays.asList(
                    of("AIza", "_-", 30),
                    of("AKIA", "", 16),
                    of("ASIA", "", 16),
                    of("ATATT", "_=-", 41),
                    of("ATBB", "", 24),
                    of("GOCSPX-", "_-", 10),
                    of("SG.", "._-", 61),
                    of("cfat_", "_-", 40),
                    of("cfk_", "_-", 40),
                    of("cfoat_", "._-", 20),
                    of("cfut_", "_-", 40),
                    of("doo_v1_", "", 64),
                    of("dop_v1_", "", 64),
                    of("dor_v1_", "", 64),
                    of("gho_", "", 20),
                    of("ghp_", "", 20),
                    of("ghr_", "", 20),
                    of("ghs_", "", 20),
                    of("ghu_", "", 20),
                    of("github_pat_", "_", 20),
                    of("glagent-", "._-", 20),
                    of("glcbt-", "._-", 20),
                    of("gldt-", "._-", 20),
                    of("glft-", "._-", 20),
                    of("glimt-", "._-", 20),
                    of("gloas-", "._-", 20),
                    of("glpat-", "._-", 20),
                    of("glptt-", "._-", 20),
                    of("glrt-", "._-", 20),
                    of("glsoat-", "._-", 20),
                    of("hf_", "", 34),
                    of("lin_api_", "", 40),
                    of("lin_oauth_", "", 40),
                    of("mat_", "_", 20),
                    of("mcr_", "_", 20),
                    of("mct_", "_", 20),
                    of("npm_", "", 36),
                    of("pypi-AgEI", "_-", 61),
                    of("rk_live_", "", 10),
                    of("rk_test_", "", 10),
                    of("shpat_", "", 32),
                    of("shpca_", "", 32),
                    of("shppa_", "", 32),
                    of("shprt_", "", 32),
                    of("shpss_", "", 32),
                    of("sk-", "", 32),
                    of("sk-admin-", "_-", 20),
                    of("sk-ant-", "_-", 20),
                    of("sk-proj-", "_-", 20),
                    of("sk-svcacct-", "_-", 20),
                    of("sk_live_", "", 10),
                    of("sk_test_", "", 10),
                    of("syt_", "_", 20),
                    of("whsec_", "+=", 10),
                    of("xapp-", "-", 10),
                    of("xoxa-", "-", 10),
                    of("xoxb-", "-", 10),
                    of("xoxc-", "-", 10),
                    of("xoxd-", "-", 10),
                    of("xoxe-", "-", 10),
                    of("xoxo-", "-", 10),
                    of("xoxp-", "-", 10),
                    of("xoxr-", "-", 10),
                    of("xoxs-", "-", 10),
                    of("ya29.", "._-", 10)));

    /**
     * Those after which a key says its kind and version, such as {@code api03-}, before what is
     * counted. Without them, {@code sk-ant-} opens a slug.
     */
    static final List<String> KINDED = Collections.singletonList("sk-ant-");

    private static final int LEAST_KIND = 2;
    private static final int MOST_KIND = 8;
    private static final int VERSION = 2;

    private static final int NONE = -1;

    final String text;
    final String joints;
    final int least;

    private Prefix(String text, String joints, int least) {
        this.text = text;
        this.joints = joints;
        this.least = least;
    }

    private static Prefix of(String text, String joints, int least) {
        return new Prefix(text, joints, least);
    }

    /** Whether a word of {@code read} opens with it, and goes on for as long as its keys do. */
    boolean opensAKeyIn(String read) {
        for (int at = read.indexOf(text); at >= 0; at = read.indexOf(text, at + 1)) {
            boolean opens = at == 0 || !Characters.isAsciiAlphanumeric(read.charAt(at - 1));
            int body = at + text.length();
            if (opens && KINDED.contains(text)) {
                body = afterAKind(read, body);
                opens = body != NONE;
            }
            if (opens && goesOn(read, body)) {
                return true;
            }
        }
        return false;
    }

    private boolean goesOn(String read, int from) {
        return from + least <= read.length()
                && read.substring(from, from + least)
                        .chars()
                        .allMatch(
                                one ->
                                        Characters.isAsciiAlphanumeric(one)
                                                || joints.indexOf(one) >= 0);
    }

    /** Where what follows the kind and the version of a key opens, or {@code NONE}. */
    private static int afterAKind(String read, int from) {
        int at = from;
        while (at < read.length()
                && at < from + MOST_KIND
                && read.charAt(at) >= 'a'
                && read.charAt(at) <= 'z') {
            at++;
        }
        int ends = at + VERSION;
        boolean said =
                at >= from + LEAST_KIND
                        && ends < read.length()
                        && read.substring(at, ends).chars().allMatch(Characters::isAsciiDigit)
                        && read.charAt(ends) == '-';
        return said ? ends + 1 : NONE;
    }
}
