import CLunarlight
import Lunarlight

/// What someone asks for: a language tag, or a pattern of one, such as
/// `de-*-DE`. Two are equal where they are written alike.
public struct LanguageRange: Sendable, CustomStringConvertible {
    let handle: Handle

    /// The range, as it is written.
    public let description: String

    /// The range `call` answers.
    private init(_ call: (Frame) throws -> LunarlightStatus) throws {
        let made = try refusing { try engine.made(freedBy: lunarlight_range_free, call: call) }
        self.handle = made
        self.description = try engine.text(of: made, lunarlight_range_text)
    }

    /// The range `text` writes.
    ///
    /// - Throws: ``TagError``, as ``LanguageTag/init(_:)``.
    public init(_ text: String) throws { try self.init(utf8: Array(text.utf8)) }

    /// The range `bytes` write.
    ///
    /// - Throws: ``TagError``, as ``LanguageTag/init(utf8:)``.
    public init(utf8 bytes: [UInt8]) throws {
        try self.init { frame in
            lunarlight_range_parse(bytes, bytes.count, &frame.handle, &frame.failure)
        }
    }

    /// The range that asks for `tag` and what is more specific.
    public init(of tag: LanguageTag) throws {
        try self.init { frame in
            lunarlight_range_of(frame.lend(tag.handle), &frame.handle, &frame.failure)
        }
    }

    /// Whether it matches `tag`, by extended filtering (RFC 4647, 3.3.2).
    public func matches(_ tag: LanguageTag) throws -> Bool {
        try engine.flag(handle, tag.handle) { frame in
            lunarlight_range_matches(frame.lend(handle), frame.lend(tag.handle), &frame.flag, &frame.failure)
        }
    }
}

extension LanguageRange: Hashable {
    public static func == (one: LanguageRange, other: LanguageRange) -> Bool { one.description == other.description }

    public func hash(into hasher: inout Hasher) { hasher.combine(description) }
}

extension LanguageTag {
    /// The tag of `available` at the place the engine wrote.
    static func chosen(_ read: JSON, _ available: [LanguageTag]) throws -> LanguageTag {
        let place = try read.needed(\.asInt)
        guard available.indices.contains(place) else {
            throw EngineError.broken("the engine chose a tag past the end of those available")
        }
        return available[place]
    }
}

extension LanguageTag {
    /// The tags of `available` that any of `ranges` matches, in the order of
    /// the ranges (RFC 4647, 3.3.2).
    public static func filter(_ ranges: [LanguageRange], available: [LanguageTag]) throws -> [LanguageTag] {
        let asked = written(ranges)
        let offered = written(available)
        let read = try refusing {
            try engine.json { frame in
                lunarlight_locale_filter(
                    asked, asked.count, offered, offered.count, &frame.buffer, &frame.failure)
            }
        }
        return try read.needed(\.items).map { try chosen($0, available) }
    }

    /// The one tag of `available` that is best for someone who asks for
    /// `ranges`, their first choice first (RFC 4647, 3.4).
    public static func lookup(_ ranges: [LanguageRange], available: [LanguageTag]) throws -> LanguageTag? {
        let asked = written(ranges)
        let offered = written(available)
        let read = try refusing {
            try engine.json { frame in
                lunarlight_locale_lookup(
                    asked, asked.count, offered, offered.count, &frame.buffer, &frame.failure)
            }
        }
        return try read.unlessNull.map { try LanguageTag.chosen($0, available) }
    }
}

/// What an `Accept-Language` header asks for. It is never refused: an entry
/// that cannot be read, and every entry past the first 32, is passed over.
public struct AcceptLanguage: Sendable, CustomStringConvertible {
    private let handle: Handle

    /// The ranges that are asked for, the most wanted first.
    public let ranges: [LanguageRange]

    /// The ranges that are not acceptable, which have a weight of zero.
    public let refused: [LanguageRange]

    /// What the header whose value is `header` asks for.
    public init(_ header: String) throws { try self.init(utf8: Array(header.utf8)) }

    /// What the header whose value is `bytes` asks for.
    public init(utf8 bytes: [UInt8]) throws {
        let made = try engine.made(freedBy: lunarlight_accept_language_free) { frame in
            lunarlight_accept_language_read(bytes, bytes.count, &frame.handle, &frame.failure)
        }
        self.handle = made
        self.ranges = try texts(try engine.json(of: made, lunarlight_accept_language_ranges))
            .map { try LanguageRange($0) }
        self.refused = try texts(try engine.json(of: made, lunarlight_accept_language_refused))
            .map { try LanguageRange($0) }
    }

    /// The one tag of `available` that is best, among those that are not
    /// refused.
    public func lookup(_ available: [LanguageTag]) throws -> LanguageTag? {
        let offered = written(available)
        let read = try engine.json(handle) { frame in
            lunarlight_accept_language_lookup(
                frame.lend(handle), offered, offered.count, &frame.buffer, &frame.failure)
        }
        return try read.unlessNull.map { try LanguageTag.chosen($0, available) }
    }

    public var description: String { "AcceptLanguage(\(ranges.map(\.description).joined(separator: ", ")))" }
}
