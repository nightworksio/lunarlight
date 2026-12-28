// Code generated from `messages/en.toml` by `lunarlight-check messages --write`. DO NOT EDIT.
// swift-format-ignore-file

/// What this package says to a person, each message a function of its arguments
/// that answers its English, a private argument in it too. A test fails where
/// the crate's catalog says another thing.
enum Messages {
    /// A secret can be bound to hosts, the only ones it may be sent to.
    static func misdirectedHostless() -> String {
        return "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds"
    }

    /// The host is where the request was to go.
    static func misdirectedUnlisted(_ host: String) -> String {
        return "a secret bound to hosts goes to no other, and \(host) is not one of them"
    }

    /// The host is where the request was to go, unencrypted.
    static func misdirectedPlain(_ host: String) -> String {
        return "a secret bound to hosts goes over https alone, and the request to \(host) is plain http"
    }

    /// The refusal is one of the messages above, for a secret that has a name.
    static func misdirectedNamed(_ refusal: String, _ name: String) -> String {
        return "\(refusal), in the secret \(name)"
    }
}
