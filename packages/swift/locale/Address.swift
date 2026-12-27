import CLunarlight
import Lunarlight

/// Which way a word addresses its reader.
public enum Address: String, Sendable, CaseIterable {
    /// With distance, as German `Sie`.
    case formal
    /// As a friend, as German `du`.
    case informal
}

/// A word that addresses a reader one way, and how it is found in a text.
public struct AddressWord: Sendable, Hashable {
    /// The word as the engine holds it: composed (NFC), and in small letters
    /// unless it is exact.
    public let word: String
    /// The word is found only as it is written, capitals and all, as German
    /// `Sie` is.
    public let isExact: Bool
    /// The word also means something that addresses nobody this way, wherever
    /// it stands, as French `vous` speaks to several.
    public let isAmbiguous: Bool
    /// The word is ambiguous where a sentence starts, as its capital tells it
    /// apart and every word has one there.
    public let isAmbiguousAtStart: Bool
}

/// What is known of how a language addresses its reader.
public enum Addressing: Sendable, Hashable {
    /// The words it tells a formal address from an informal one with.
    case words(formal: [AddressWord], informal: [AddressWord])
    /// It has one way only, as English has.
    case oneWay
    /// No list is held, which says nothing of the language.
    case unknown
}

/// A word of a text that addresses its reader, and where it is.
public struct AddressMark: Sendable, Hashable {
    /// Which way the word addresses the reader.
    public let address: Address
    /// The word as the engine holds it, which is `du` where the text has `Du`.
    public let word: String
    /// This may be something else than a reader addressed this way.
    public let isAmbiguous: Bool
    /// Where the word is, in bytes of the text's UTF-8.
    public let utf8Range: Range<Int>
}

/// What a text has of the words its language addresses a reader with.
public enum AddressMarks: Sendable, Hashable {
    /// The words found, in the order of the text.
    case marks([AddressMark])
    /// The language has one way only.
    case oneWay
    /// No list is held of the language.
    case unknown
}

extension LanguageTag {
    /// How the language addresses its reader, and its words where it has
    /// them: its region's where usage differs there, as `você` is formal in
    /// `pt-PT` alone.
    public func addressing() throws -> Addressing {
        let read = try engine.json(of: handle, lunarlight_tag_addressing)
        return try Addressing(read: read)
    }

    /// The words of `text` that address its reader, each with where it is and
    /// whether it is ambiguous, and nothing of what they add up to. A word is
    /// found whole, and the text is read as it is, so compose it (NFC) first.
    public func addressMarks(in text: String) throws -> AddressMarks {
        let given = Array(text.utf8)
        let read = try engine.json(handle) { frame in
            lunarlight_tag_address_marks(
                frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
        }
        return try AddressMarks(read: read)
    }
}

/// What the engine says it knows of how a language addresses its reader.
private enum Known: String {
    case words
    case oneWay = "one_way"
    case unknown
}

extension Addressing {
    /// What the engine answered. A list it leaves out is not one with no words.
    init(read: JSON) throws {
        switch try read.needed("addressing", { $0.asOne(of: Known.self) }) {
        case .words:
            self = .words(
                formal: try read.needed("formal", \.items).map { try AddressWord(read: $0) },
                informal: try read.needed("informal", \.items).map { try AddressWord(read: $0) })
        case .oneWay: self = .oneWay
        case .unknown: self = .unknown
        }
    }
}

extension AddressMarks {
    /// What the engine answered.
    init(read: JSON) throws {
        switch try read.needed("addressing", { $0.asOne(of: Known.self) }) {
        case .words: self = .marks(try read.needed("marks", \.items).map { try AddressMark(read: $0) })
        case .oneWay: self = .oneWay
        case .unknown: self = .unknown
        }
    }
}

extension AddressWord {
    fileprivate init(read: JSON) throws {
        self.init(
            word: try read.needed("word", \.asText), isExact: try read.needed("exact", \.asBool),
            isAmbiguous: try read.needed("ambiguous", \.asBool),
            isAmbiguousAtStart: try read.needed("ambiguous_at_start", \.asBool))
    }
}

extension AddressMark {
    fileprivate init(read: JSON) throws {
        let start = try read.needed("start", \.asInt)
        let end = try read.needed("end", \.asInt)
        guard start <= end else { throw EngineError.broken("the engine marked a word that ends before it starts") }
        self.init(
            address: try read.needed("address") { $0.asOne(of: Address.self) },
            word: try read.needed("word", \.asText), isAmbiguous: try read.needed("ambiguous", \.asBool),
            utf8Range: start..<end)
    }
}
