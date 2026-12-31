// `LunarlightHTTP`: byte ranges (RFC 9110, section 14), a `Range` written and
// read, a `Content-Range` read, how a server answers a range, and what came
// back held to what was asked, over the engine of the Rust crate
// lunarlight-http.
//
// A client that seeks and takes what a server sends for the part it asked for
// plays or writes the wrong bytes at the right place, so what comes back is
// held to the range first.

import Lunarlight

/// The part of the engine this module calls.
let engine = Component("http")

/// A `Range` or a `Content-Range` that cannot be read.
public struct ByteRangeError: Refusal, Equatable {
    /// `unit`, `malformed`, `number`, `backwards`, `beyond` or `too_many`.
    public let kind: String
    public let message: String
    /// The byte of the field it is at, the first being 0.
    public let offset: Int
    public let said: JSON?
}

/// An answer that is not what was asked for.
public struct PartError: Refusal, Equatable {
    /// Why it is not.
    public enum Reason: String, Sendable, CaseIterable {
        /// A part came back where the whole was asked for.
        case partial
        /// The whole came back where a part was asked for, which a server may
        /// answer: a client that takes it starts from its first byte.
        case whole
        /// No part that was asked for is there.
        case unsatisfiable
        /// The status is none of `200`, `206` and `416`.
        case status
        /// A `206` has no one `Content-Range` that names a part.
        case contentRange = "content_range"
        /// It names another part than the one that was asked for.
        case otherPart = "other_part"
    }

    public let reason: Reason
    public let message: String
    public let said: JSON?

    public var kind: String { reason.rawValue }
}

/// What `work` answers, a field that cannot be read as a ``ByteRangeError``.
func reading<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError where !said.isEveryones {
        throw ByteRangeError(
            kind: said.kind, message: said.message, offset: try said.detail.needed("at", \.asInt),
            said: said.said)
    }
}
