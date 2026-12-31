// `LunarlightLocale`: language tags (RFC 5646), the ranges someone asks for
// (RFC 4647), `Accept-Language` (RFC 9110), and how systems spell a language
// their own way, over the engine of the Rust crate lunarlight-locale.

import Lunarlight

/// The part of the engine this module calls.
let engine = Component("locale")

/// Why a text is no tag or no range, or a tag cannot be said.
public struct TagError: Refusal, Equatable {
    /// `too_long`, `not_utf8`, `malformed`, `repeated`, `unregistered`,
    /// `no_likely_subtags` or `unspellable`.
    public let kind: String
    public let message: String
    /// The part of the tag it is refused for, where it names one.
    public let subtag: String?
    public let said: JSON?
}

/// What `work` answers, a refusal of the engine's as a ``TagError``.
func refusing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError where !said.isEveryones {
        throw TagError(
            kind: said.kind, message: said.message, subtag: try said.detail.omissible("subtag", \.asText),
            said: said.said)
    }
}
