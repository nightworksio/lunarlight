// Code generated from `messages/en.toml` by `lunarlight-check messages --write`. DO NOT EDIT.
package io.nightworks.lunarlight.secret;

/**
 * What this package says to a person, each message a function of its arguments
 * that answers its English, a private argument in it too. A test fails where
 * the crate's catalog says another thing.
 * A message of no arguments is a constant.
 */
final class Messages {
    private Messages() {}

    /** A secret can be bound to hosts, the only ones it may be sent to. */
    static final String MISDIRECTED_HOSTLESS = "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds";

    /** The host is where the request was to go. */
    static String misdirectedUnlisted(String host) {
        return "a secret bound to hosts goes to no other, and " + host + " is not one of them";
    }

    /** The host is where the request was to go, unencrypted. */
    static String misdirectedPlain(String host) {
        return "a secret bound to hosts goes over https alone, and the request to " + host + " is plain http";
    }

    /** The refusal is one of the messages above, for a secret that has a name. */
    static String misdirectedNamed(String refusal, String name) {
        return refusal + ", in the secret " + name;
    }
}
