import CLunarlight
import Lunarlight

/// The plural rules of a locale, cardinal (`1 file`) or ordinal (`1st`).
public struct PluralRules: Sendable, CustomStringConvertible {
    /// CLDR's samples of the numbers a category is for.
    public struct Samples: Sendable, Hashable {
        /// Whole numbers and ranges of them, each as CLDR writes it.
        public let integers: [String]
        public let decimals: [String]
        /// Whether CLDR's list goes on past them.
        public let hasMoreIntegers: Bool
        public let hasMoreDecimals: Bool
    }

    private let handle: Handle

    /// The rules by which `locale` counts.
    public static func cardinal(_ locale: String) throws -> PluralRules {
        let given = Array(locale.utf8)
        return try PluralRules { frame in
            lunarlight_plural_rules_cardinal(given, given.count, &frame.handle, &frame.failure)
        }
    }

    /// The rules by which `locale` orders.
    public static func ordinal(_ locale: String) throws -> PluralRules {
        let given = Array(locale.utf8)
        return try PluralRules { frame in
            lunarlight_plural_rules_ordinal(given, given.count, &frame.handle, &frame.failure)
        }
    }

    private init(_ call: (Frame) throws -> LunarlightStatus) throws {
        self.handle = try engine.made(freedBy: lunarlight_plural_rules_free, call: call)
    }

    /// The category of `number`, such as `one` or `other`: `1.0` is not `1`.
    public func category(of number: MessageNumber) throws -> String { try category(ofText: number.description) }

    /// The category of the number `text` writes, as MF2 writes one.
    ///
    /// - Throws: ``EngineError`` of kind `request` for a text that writes no
    ///   number.
    public func category(ofText text: String) throws -> String {
        let given = Array(text.utf8)
        return try evaluating {
            try engine.said(handle) { frame in
                lunarlight_plural_rules_category(
                    frame.lend(handle), given, given.count, &frame.said, &frame.failure)
            }
        }
    }

    /// Its categories, each with the rule that chooses it.
    public func categories() throws -> [String: String] {
        try PluralRules.categories(try engine.json(of: handle, lunarlight_plural_rules_categories))
    }

    /// The categories the engine wrote.
    static func categories(_ read: JSON) throws -> [String: String] {
        var categories: [String: String] = [:]
        for member in try read.needed(\.members) { categories[member.name] = try member.value.needed(\.asText) }
        return categories
    }

    /// CLDR's samples of the numbers each category is for, by category.
    public func samples() throws -> [String: Samples] { try PluralRules.samples(try writtenSamples()) }

    /// The samples the engine wrote.
    static func samples(_ read: JSON) throws -> [String: Samples] {
        var samples: [String: Samples] = [:]
        for member in try read.needed(\.members) {
            samples[member.name] = Samples(
                integers: try member.value.needed("integers", \.asTexts),
                decimals: try member.value.needed("decimals", \.asTexts),
                hasMoreIntegers: try member.value.needed("more_integers", \.asBool),
                hasMoreDecimals: try member.value.needed("more_decimals", \.asBool))
        }
        return samples
    }

    /// The samples, as every language's vectors write them.
    package func writtenSamples() throws -> JSON { try engine.json(of: handle, lunarlight_plural_rules_samples) }

    public var description: String { "PluralRules" }
}

/// What a `Plural-Forms` field says: how many forms a language has, and which
/// of them a count takes.
public struct PluralForms: Sendable, CustomStringConvertible {
    private let handle: Handle

    /// The field as it is written back, `nplurals=N; plural=EXPR;`, with the
    /// parentheses C needs and no others.
    public let description: String

    /// How many forms the language has.
    public let count: Int

    /// The value of a field, `nplurals=N; plural=EXPR;`.
    ///
    /// - Throws: ``UnreadableMessage`` with the problem and its place.
    public init(_ value: String) throws {
        let given = Array(value.utf8)
        self = try PluralForms(
            try reading {
                try engine.made(freedBy: lunarlight_plural_forms_free) { frame in
                    lunarlight_plural_forms_parse(given, given.count, &frame.handle, &frame.failure)
                }
            })
    }

    /// The field of a PO header, the msgstr of the entry with an empty msgid,
    /// `nil` where it has none.
    ///
    /// - Throws: ``UnreadableMessage`` for one that cannot be read or is there
    ///   twice, with its place in the header.
    public static func inHeader(_ header: String) throws -> PluralForms? {
        let given = Array(header.utf8)
        let handle = try reading {
            try engine.run { frame -> Handle? in
                try frame.done(
                    lunarlight_plural_forms_from_header(
                        given, given.count, &frame.handle, &frame.failure))
                return frame.takeHandle(lunarlight_plural_forms_free)
            }
        }
        return try handle.map { try PluralForms($0) }
    }

    private init(_ handle: Handle) throws {
        self.handle = handle
        self.description = try engine.text(of: handle, lunarlight_plural_forms_written)
        self.count = try engine.count(of: handle, lunarlight_plural_forms_nplurals)
    }

    /// The value of the expression for `count`.
    ///
    /// - Throws: ``UnevaluableForms`` for a count it has none for.
    public func evaluate(_ count: UInt64) throws -> UInt64 { try evaluate(text: String(count)) }

    /// The value of the expression for the count `text` writes, as a
    /// catalogue writes one.
    ///
    /// - Throws: ``EngineError`` of kind `request` for a text that is none.
    public func evaluate(text: String) throws -> UInt64 {
        let given = Array(text.utf8)
        let written = try evaluating {
            try engine.text(handle) { frame in
                lunarlight_plural_forms_evaluate(
                    frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
            }
        }
        guard let value = UInt64(written) else { throw EngineError.broken("the engine wrote a value that is no count") }
        return value
    }

    /// The form gettext takes for `count`: the value of the expression, or
    /// the first form where it has none or it is not below ``count``.
    public func form(for count: UInt64) throws -> Int { try form(forText: String(count)) }

    /// The form gettext takes for the count `text` writes.
    ///
    /// - Throws: ``EngineError`` of kind `request` for a text that is none.
    public func form(forText text: String) throws -> Int {
        let given = Array(text.utf8)
        return try evaluating {
            try engine.count(handle) { frame in
                lunarlight_plural_forms_form(
                    frame.lend(handle), given, given.count, &frame.count, &frame.failure)
            }
        }
    }

    /// How the forms go with the cardinal categories CLDR gives `locale`:
    /// `forms`, the categories of each form; `names`, the category that names
    /// each form, or null; `findings`, where the field and CLDR disagree; and
    /// `agrees`, whether there is none.
    ///
    /// - Throws: ``EngineError`` of kind `request` for a locale that is no
    ///   language tag.
    public func categories(for locale: String) throws -> JSON {
        let given = Array(locale.utf8)
        return try engine.json(handle) { frame in
            lunarlight_plural_forms_categories(
                frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
        }
    }
}
