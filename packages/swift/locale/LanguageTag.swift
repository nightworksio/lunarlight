import CLunarlight
import Lunarlight

/// A system that spells a language its own way.
public enum Spelling: String, Sendable, CaseIterable {
    /// `nl_BE.UTF-8`.
    case posix
    /// `b+nl+BE` and `nl-rBE`.
    case android
    /// `nl_BE`.
    case underscored
    /// The tag itself, `nl-BE`.
    case bcp47
}

/// Which way a language is written.
public enum Direction: String, Sendable, CaseIterable {
    case leftToRight = "ltr"
    case rightToLeft = "rtl"
}

/// A well-formed language tag, such as `nl-BE` or `zh-Hant-TW`, written in
/// the case RFC 5646 writes each part in. Two are equal where they are
/// written alike.
public struct LanguageTag: Sendable, CustomStringConvertible {
    /// The parts of a tag.
    public struct Parts: Sendable, Hashable {
        public let language: String?
        public let extendedLanguage: String?
        public let script: String?
        public let region: String?
        public let variants: [String]
        public let extensions: String?
        public let privateUse: String?
    }

    let handle: Handle

    /// The tag, as it is written.
    public let description: String

    /// The tag `handle` holds.
    private init(_ handle: Handle) throws {
        self.handle = handle
        self.description = try engine.text(of: handle, lunarlight_tag_text)
    }

    /// The tag `call` answers.
    private static func made(_ call: (Frame) throws -> LunarlightStatus) throws -> LanguageTag? {
        try refusing {
            let handle = try engine.run { frame -> Handle? in
                try frame.done(try call(frame))
                return frame.takeHandle(lunarlight_tag_free)
            }
            return try handle.map { try LanguageTag($0) }
        }
    }

    /// The same, where `call` always answers one.
    private static func one(_ call: (Frame) throws -> LunarlightStatus) throws -> LanguageTag {
        guard let tag = try made(call) else { throw EngineError.broken("the engine made no handle") }
        return tag
    }

    /// The tag `make` answers of this one.
    private func derived(_ make: MakesHandle) throws -> LanguageTag {
        try refusing { try LanguageTag(try engine.made(of: handle, make, freedBy: lunarlight_tag_free)) }
    }

    // MARK: Reading one

    /// The tag `text` writes.
    ///
    /// - Throws: ``TagError`` of kind `too_long`, `malformed` or `repeated`.
    public init(_ text: String) throws { try self.init(utf8: Array(text.utf8)) }

    /// The tag `bytes` write, as a header or a file hands them over: their
    /// length is read first, and then that they are UTF-8.
    ///
    /// - Throws: ``TagError`` of a kind ``init(_:)`` has, or `not_utf8`.
    public init(utf8 bytes: [UInt8]) throws {
        self = try LanguageTag.one { frame in
            lunarlight_tag_parse(bytes, bytes.count, &frame.handle, &frame.failure)
        }
    }

    /// The language `name` is the English or the own name of, matched without
    /// case or accents, `nil` where it is none.
    public static func named(_ name: String) throws -> LanguageTag? {
        let given = Array(name.utf8)
        return try made { frame in
            lunarlight_tag_named(given, given.count, &frame.handle, &frame.failure)
        }
    }

    /// The language `text` spells in the system `spelling`.
    public init(_ text: String, spelled spelling: Spelling) throws {
        try self.init(utf8: Array(text.utf8), spelled: spelling)
    }

    /// The language `bytes` spell in the system `spelling`.
    public init(utf8 bytes: [UInt8], spelled spelling: Spelling) throws {
        let system = Array(spelling.rawValue.utf8)
        self = try LanguageTag.one { frame in
            lunarlight_locale_read_spelled(
                system, system.count, bytes, bytes.count, &frame.handle, &frame.failure)
        }
    }

    /// The language `text` spells in whichever system wrote it, and that
    /// system, told from the marks only it makes.
    public static func spelled(_ text: String) throws -> (tag: LanguageTag, spelling: Spelling) {
        try spelled(utf8: Array(text.utf8))
    }

    /// The language `bytes` spell in whichever system wrote them.
    public static func spelled(utf8 bytes: [UInt8]) throws -> (tag: LanguageTag, spelling: Spelling) {
        try refusing {
            let (handle, said) = try engine.run { frame -> (Handle?, String) in
                try frame.done(
                    lunarlight_locale_read_any_spelled(
                        bytes, bytes.count, &frame.handle, &frame.said, &frame.failure))
                return (frame.takeHandle(lunarlight_tag_free), frame.takeSaid())
            }
            guard let handle, let spelling = Spelling(rawValue: said) else {
                throw EngineError.broken("the engine names a system there is not")
            }
            return (try LanguageTag(handle), spelling)
        }
    }

    // MARK: What it says

    /// Its parts.
    public func parts() throws -> Parts { try Parts(try writtenParts()) }

    /// Its parts, as every language's vectors write them.
    package func writtenParts() throws -> JSON { try engine.json(of: handle, lunarlight_tag_parts) }

    /// The one form of the tags that mean the same (RFC 5646, 4.5).
    public func canonical() throws -> LanguageTag { try derived(lunarlight_tag_canonical) }

    /// The tag with the script and region it leaves out, as CLDR finds them
    /// likely.
    ///
    /// - Throws: ``TagError`` of kind `no_likely_subtags` for a language CLDR
    ///   knows nothing of.
    public func maximized() throws -> LanguageTag { try derived(lunarlight_tag_maximize) }

    /// The shortest tag that ``maximized()`` gives the same tag for.
    public func minimized() throws -> LanguageTag { try derived(lunarlight_tag_minimize) }

    /// Asks the IANA registry whether each subtag exists.
    ///
    /// - Throws: ``TagError`` of kind `unregistered`, with the first subtag
    ///   that does not.
    public func validate() throws { try refusing { try engine.told(handle, lunarlight_tag_validate) } }

    /// What CLDR calls the language in English, `nil` where it calls it
    /// nothing.
    public func englishName() throws -> String? { try engine.optional(of: handle, lunarlight_tag_english_name) }

    /// What CLDR calls the language in that language, `nil` where it calls it
    /// nothing.
    public func ownName() throws -> String? { try engine.optional(of: handle, lunarlight_tag_own_name) }

    /// Which way the language is written.
    public func direction() throws -> Direction {
        let said = try engine.said(of: handle, lunarlight_tag_direction)
        guard let direction = Direction(rawValue: said) else {
            throw EngineError.broken("the engine names a direction there is not")
        }
        return direction
    }

    /// The tag as the system `spelling` spells it.
    ///
    /// - Throws: ``TagError`` of kind `unspellable`, with the part that
    ///   cannot be said.
    public func spelled(_ spelling: Spelling) throws -> String {
        let system = Array(spelling.rawValue.utf8)
        return try refusing {
            try engine.text(handle) { frame in
                lunarlight_locale_write_spelled(
                    system, system.count, frame.lend(handle), &frame.buffer, &frame.failure)
            }
        }
    }

    /// Whether `code` is a code of ISO 639-1, in any case.
    public static func isISO6391(_ code: String) throws -> Bool {
        let given = Array(code.utf8)
        return try engine.flag { frame in
            lunarlight_locale_is_iso_639_1(given, given.count, &frame.flag, &frame.failure)
        }
    }

    /// `text`, and what is left of it each time a subtag is dropped from its
    /// end, longest first. The text need not be a tag, and is never refused.
    public static func shortened(_ text: String) throws -> [String] {
        let given = Array(text.utf8)
        let read = try engine.json { frame in
            lunarlight_locale_shortened(given, given.count, &frame.buffer, &frame.failure)
        }
        return try texts(read)
    }

    /// The tags to look for, most specific first, for someone who asks for
    /// `tags`.
    public static func fallbacks(_ tags: [LanguageTag]) throws -> [LanguageTag] {
        let given = written(tags)
        let read = try refusing {
            try engine.json { frame in
                lunarlight_locale_fallbacks(given, given.count, &frame.buffer, &frame.failure)
            }
        }
        return try texts(read).map { try LanguageTag($0) }
    }
}

extension LanguageTag.Parts {
    /// The parts the engine wrote, which leaves out each the tag has not.
    init(_ read: JSON) throws {
        self.language = try read.omissible("language", \.asText)
        self.extendedLanguage = try read.omissible("extlang", \.asText)
        self.script = try read.omissible("script", \.asText)
        self.region = try read.omissible("region", \.asText)
        self.variants = try read.omissible("variants", \.asTexts) ?? []
        self.extensions = try read.omissible("extensions", \.asText)
        self.privateUse = try read.omissible("private_use", \.asText)
    }
}

extension LanguageTag: Hashable {
    public static func == (one: LanguageTag, other: LanguageTag) -> Bool { one.description == other.description }

    public func hash(into hasher: inout Hasher) { hasher.combine(description) }
}

/// The texts the engine wrote as a list.
func texts(_ read: JSON) throws -> [String] {
    try read.needed(\.asTexts)
}

/// The text of each of `items`, as the engine is handed a list.
func written(_ items: [some CustomStringConvertible]) -> [UInt8] { JSON.texts(items.map(\.description)).bytes }
