import CLunarlight
import Lunarlight

/// The syntax a message is written in.
public enum Syntax: String, Sendable, CaseIterable {
    /// ICU MessageFormat.
    case mf1
    /// MessageFormat 2.
    case mf2

    var bytes: [UInt8] { Array(rawValue.utf8) }
}

/// A message that was read, and has nothing wrong with it.
public struct Message: Sendable, CustomStringConvertible {
    /// An argument of a message.
    public struct Argument: Sendable, Hashable {
        /// The kinds of value it is taken for.
        public let kinds: [String]
        /// The first place it stands, in bytes of the message's UTF-8.
        public let utf8Range: Range<Int>
    }

    /// What someone should look at in a message.
    public struct Finding: Sendable, Hashable {
        public let kind: String
        /// What it is about.
        public let name: String
        /// Where it is, in bytes of the message's UTF-8.
        public let utf8Range: Range<Int>
        /// The category a slip of a key meant.
        public let meant: String?
    }

    let handle: Handle

    /// The message `text` writes in `syntax`.
    ///
    /// - Throws: ``UnreadableMessage`` with every problem found in it.
    public init(_ text: String, _ syntax: Syntax) throws {
        let given = Array(text.utf8)
        let written = syntax.bytes
        self.handle = try reading {
            try engine.made(freedBy: lunarlight_message_free) { frame in
                lunarlight_message_parse(
                    given, given.count, written, written.count, &frame.handle, &frame.failure)
            }
        }
    }

    /// Its arguments, by name.
    public func arguments() throws -> ByName<Argument> {
        try Message.arguments(try engine.json(of: handle, lunarlight_message_arguments))
    }

    /// The arguments the engine found.
    static func arguments(_ read: JSON) throws -> ByName<Argument> {
        var arguments: ByName<Argument> = [:]
        for member in try read.needed(\.members) {
            arguments[member.name] = Argument(
                kinds: try member.value.needed("kinds", \.asTexts), utf8Range: try place(member.value))
        }
        return arguments
    }

    /// What someone should look at in it, written for `locale`.
    ///
    /// - Throws: ``EngineError`` of kind `request` for a locale that is no
    ///   language tag.
    public func check(for locale: String) throws -> [Finding] {
        let given = Array(locale.utf8)
        return try Message.findings(
            try engine.json(handle) { frame in
                lunarlight_message_check(
                    frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
            })
    }

    /// What someone should look at in it, as a translation of `source`.
    public func compare(with source: Message) throws -> [Finding] {
        try Message.findings(
            try engine.json(handle, source.handle) { frame in
                lunarlight_message_compare(
                    frame.lend(handle), frame.lend(source.handle), &frame.buffer, &frame.failure)
            })
    }

    /// The findings the engine wrote: a list, which is empty for a message
    /// with nothing to look at alone.
    static func findings(_ read: JSON) throws -> [Finding] {
        try read.needed(\.items).map { one in
            Finding(
                kind: try one.needed("kind", \.asText), name: try one.needed("name", \.asText),
                utf8Range: try place(one), meant: try one.nullable("meant", \.asText))
        }
    }

    public var description: String { "Message" }
}

/// How a message is written as a pseudo-localised one of the same syntax: its
/// letters accented, each text lengthened by a share in 100, and all it says
/// in brackets.
public struct Pseudo: Sendable, Hashable {
    /// The options that ship by a name.
    public enum Preset: String, Sendable, CaseIterable {
        case accented
        case bracketed
        case expanded
    }

    /// The most a text is lengthened by, in 100.
    public static let mostShare = 200

    /// The longest bracket, in bytes of UTF-8.
    public static let mostBracketBytes = 16

    private let options: [UInt8]

    /// The options of `preset`.
    public init(_ preset: Preset) throws { try self.init(["preset": .text(preset.rawValue)]) }

    /// Options of the caller's own: whether letters are accented, the share
    /// in 100 each text is lengthened by, and what is written before and after
    /// all a message says.
    ///
    /// - Throws: ``PseudoRefusal`` for a share or a bracket past its bounds.
    public init(isAccented: Bool, share: Int, opening: String = "", closing: String = "") throws {
        try self.init([
            "accents": .bool(isAccented), "share": .whole(share), "open": .text(opening), "close": .text(closing),
        ])
    }

    /// The options, once the engine has written the empty message with them,
    /// so each one there is is one a message is written with.
    private init(_ options: JSON) throws {
        self.options = options.bytes
        _ = try written("", .mf2)
    }

    /// `text`, a message in `syntax`, written as a pseudo-localised message in
    /// the same syntax.
    ///
    /// - Throws: ``UnreadableMessage`` for one that has something wrong with
    ///   it, and ``PseudoRefusal`` for one that would be written longer than
    ///   one that is read.
    public func written(_ text: String, _ syntax: Syntax) throws -> String {
        let given = Array(text.utf8)
        let system = syntax.bytes
        return try reading {
            try engine.text { frame in
                lunarlight_messageformat_pseudo(
                    given, given.count, system, system.count, options, options.count, &frame.buffer,
                    &frame.failure)
            }
        }
    }

    /// `text`, a plain message of Laravel, written as a pseudo-localised one:
    /// each segment by itself, and the condition it begins with, the `|`
    /// between two and every `:name` as they are.
    ///
    /// - Throws: ``PseudoRefusal`` for one that is, or would be written,
    ///   longer than one that is read.
    public func written(laravel text: String) throws -> String {
        let given = Array(text.utf8)
        return try reading {
            try engine.text { frame in
                lunarlight_messageformat_pseudo_laravel(
                    given, given.count, options, options.count, &frame.buffer, &frame.failure)
            }
        }
    }

    /// `text`, in a syntax of the caller's own, written as a pseudo-localised
    /// one around the ranges to keep, in their order: the bytes in UTF-8 of
    /// the placeholders the caller found.
    ///
    /// - Throws: ``PseudoRefusal`` for a range out of order, past the end or
    ///   within a character, and for a text that is, or would be written,
    ///   longer than a message that is read.
    public func written(_ text: String, keeping utf8Ranges: [Range<Int>]) throws -> String {
        let given = Array(text.utf8)
        let kept = Self.ranges(utf8Ranges)
        return try reading {
            try engine.text { frame in
                lunarlight_messageformat_pseudo_keeping(
                    given, given.count, kept, kept.count, options, options.count, &frame.buffer,
                    &frame.failure)
            }
        }
    }

    /// `text`, a message in `syntax`, written as ``written(_:_:)`` writes it,
    /// but for what of its texts is in the ranges to keep, the bytes in UTF-8
    /// the caller found: that is written as it is, with the escapes of the
    /// syntax, and is not lengthened for. A character is in a range by the
    /// byte the source writes it at.
    ///
    /// - Throws: ``UnreadableMessage`` for one that has something wrong with
    ///   it, and then ``PseudoRefusal`` for a range out of its place, and for
    ///   one that would be written longer than one that is read.
    public func written(_ text: String, _ syntax: Syntax, keeping utf8Ranges: [Range<Int>]) throws -> String {
        let given = Array(text.utf8)
        let system = syntax.bytes
        let kept = Self.ranges(utf8Ranges)
        return try reading {
            try engine.text { frame in
                lunarlight_messageformat_pseudo_write_keeping(
                    given, given.count, system, system.count, kept, kept.count, options, options.count,
                    &frame.buffer, &frame.failure)
            }
        }
    }

    /// `text`, a plain message of Laravel, written as ``written(laravel:)``
    /// writes it, but for what is in the ranges to keep, the bytes in UTF-8
    /// the caller found: that is written as it is.
    ///
    /// - Throws: ``PseudoRefusal`` for one that is too long, and then for a
    ///   range out of its place, and for one that would be written too long.
    public func written(laravel text: String, keeping utf8Ranges: [Range<Int>]) throws -> String {
        let given = Array(text.utf8)
        let kept = Self.ranges(utf8Ranges)
        return try reading {
            try engine.text { frame in
                lunarlight_messageformat_pseudo_laravel_keeping(
                    given, given.count, kept, kept.count, options, options.count, &frame.buffer,
                    &frame.failure)
            }
        }
    }

    /// The ranges to keep as the engine reads them.
    private static func ranges(_ utf8Ranges: [Range<Int>]) -> [UInt8] {
        JSON.list(utf8Ranges.map { [.whole($0.lowerBound), .whole($0.upperBound)] }).bytes
    }
}
