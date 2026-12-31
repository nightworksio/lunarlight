// `LunarlightHLS`: an HLS playlist read within limits, every address in it
// found and resolved, and the playlist written again with addresses replaced
// and every other byte as it was, over the engine of the Rust crate
// lunarlight-hls.

import Lunarlight

/// The part of the engine this module calls.
let engine = Component("hls")

/// A playlist that is none the reader takes, or an address it is not written
/// again with. It names a place and nothing of the playlist, whose addresses
/// often carry a token.
public struct PlaylistError: Refusal, Equatable {
    /// Why, by the name every language shares, such as `not_a_playlist`,
    /// `mixed_kinds` or `bad_replacement`.
    public let kind: String
    public let message: String
    /// The line it is about, from 1.
    public let line: Int
    /// The byte it is at, the first being 0.
    public let offset: Int
    public let said: JSON?
}

/// What `work` answers, a refusal of the reader's as a ``PlaylistError``.
func refusing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError where !said.isEveryones {
        throw PlaylistError(
            kind: said.kind, message: said.message, line: try said.detail.needed("line", \.asInt),
            offset: try said.detail.needed("at", \.asInt), said: said.said)
    }
}
