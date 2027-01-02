// `LunarlightMessageFormat`: ICU MessageFormat (mf1) and MessageFormat 2
// (mf2) read, checked and written, CLDR's plural rules, and gettext's
// `Plural-Forms`, over the engine of the Rust crate
// lunarlight-messageformat.

import Lunarlight

/// The part of the engine this module calls.
let engine = Component("messageformat")

/// Something wrong with a message, by its kind and its place.
public struct MessageProblem: Sendable, Hashable {
    public let kind: String
    /// The line its first byte is on, from 1. A message's lines end at `\n`,
    /// `\r\n` and a lone `\r`, and a `Plural-Forms` header's at `\n` and
    /// `\r\n`, as gettext splits it.
    public let line: Int
    /// Where it is, in bytes of the message's UTF-8.
    public let utf8Range: Range<Int>

    init(_ read: JSON) throws {
        self.kind = try read.needed("kind", \.asText)
        self.line = try read.needed("line", \.asInt)
        self.utf8Range = try place(read)
    }
}

/// The place `read` names by its `start` and its `end`.
func place(_ read: JSON) throws -> Range<Int> {
    let start = try read.needed("start", \.asInt)
    let end = try read.needed("end", \.asInt)
    guard start <= end else {
        throw EngineError.broken("the engine names a place there is not")
    }
    return start..<end
}

/// A message or a `Plural-Forms` field that cannot be read.
public struct UnreadableMessage: Refusal, Equatable {
    /// The first problem's kind.
    public let kind: String
    public let message: String
    /// Every problem found, in their order.
    public let problems: [MessageProblem]
    public let said: JSON?
}

/// A `Plural-Forms` expression that has no value for a count.
public struct UnevaluableForms: Refusal, Equatable {
    /// `division_by_zero` or `too_deep`.
    public let kind: String
    public let message: String
    public let said: JSON?
}

/// Options of a ``Pseudo`` past their bounds, a message it would write too
/// long, or a range to keep out of its place.
public struct PseudoRefusal: Refusal, Equatable {
    static let kinds: Set<String> = [
        "share_out_of_bounds", "bracket_too_long", "bracket_character", "pseudo_too_long", "keep_out_of_place",
    ]

    /// `share_out_of_bounds`, `bracket_too_long`, `bracket_character`,
    /// `pseudo_too_long` or `keep_out_of_place`.
    public let kind: String
    public let message: String
    public let said: JSON?
}

/// What `work` answers, a refusal to read as an ``UnreadableMessage`` or a
/// ``PseudoRefusal``.
func reading<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError where !said.isEveryones {
        if PseudoRefusal.kinds.contains(said.kind) {
            throw PseudoRefusal(kind: said.kind, message: said.message, said: said.said)
        }
        let problems = try said.detail.needed("errors", \.items).map { try MessageProblem($0) }
        throw UnreadableMessage(kind: said.kind, message: said.message, problems: problems, said: said.said)
    }
}

/// What `work` answers, a refusal to evaluate as ``UnevaluableForms``, and a
/// number or a count that is none as an ``EngineError`` of kind `request`:
/// what was handed over cannot be read, in the words the engine says it in.
func evaluating<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError {
        switch said.kind {
        case "division_by_zero", "too_deep":
            throw UnevaluableForms(kind: said.kind, message: said.message, said: said.said)
        case "not_a_number", "not_a_count":
            throw EngineError(kind: EngineError.request, message: said.message, detail: said.detail)
        default: throw said
        }
    }
}
