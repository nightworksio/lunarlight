// `LunarlightRedact`: credentials taken out of a text, a JSON value or a
// stream, over the engine of the Rust crate lunarlight-redact.
//
// Three kinds of rule work together in a `Redactor`: by key, by shape and by
// known value. Four promises hold for every one of them: the rules read the
// text as it arrived; redacting twice is redacting once; a stream answers as
// a text does, wherever its input was cut; and twice the text is twice the
// work, whatever is in it.

import Lunarlight

/// The part of the engine this module calls.
let engine = Component("redact")

/// Rules that cannot be made, a value too large to read, or a text that holds
/// a secret a gate was given.
public struct RedactError: Refusal, Equatable {
    /// Why.
    public enum Reason: String, Sendable, CaseIterable {
        /// A marker the redactor cannot have.
        case marker
        /// A shape that cannot be made: ``RedactError/name`` is the shape's,
        /// and ``RedactError/detail`` why.
        case pattern
        /// Known values too many, or too long, to look for at once.
        case known
        /// A key too short to draw markers with.
        case markerKey = "marker_key"
        /// A text that cannot be written in place of a known value.
        case replacement
        /// A value that holds more than ``Redactor/mostValues`` values.
        case tooMany = "too_many"
        /// A text that holds a secret a ``Gate`` was given, which the message
        /// does not name.
        case leak
    }

    public let reason: Reason
    public let message: String
    /// The name of the shape, where one is refused.
    public let name: String?
    /// Why the shape cannot be made, where one is refused.
    public let detail: String?
    public let said: JSON?

    public var kind: String { reason.rawValue }

    init?(_ said: EngineError) throws {
        guard let reason = Reason(rawValue: said.kind) else { return nil }
        self.reason = reason
        self.message = said.message
        self.name = try said.detail.omissible("name", \.asText)
        self.detail = try said.detail.omissible("reason", \.asText)
        self.said = said.said
    }
}

/// What `work` answers, a refusal of the engine's as a ``RedactError``.
func refusing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError {
        if let refusal = try RedactError(said) { throw refusal }
        throw said
    }
}

/// The texts the engine wrote as a list.
func texts(_ read: JSON) throws -> [String] {
    try read.needed(\.asTexts)
}
