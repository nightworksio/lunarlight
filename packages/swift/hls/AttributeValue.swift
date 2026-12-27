import CLunarlight
import Lunarlight

/// The value of a tag's attribute, as it is written: with its quotes, where it
/// is a quoted string.
///
/// Its type is the attribute's and not the value's own, so it is kept as it is
/// written and read as a type by who knows the attribute. It may be an address
/// with a token in it, and so it is shown by its length.
public struct AttributeValue: Sendable, Hashable, Redacting {
    /// The value as a playlist writes it.
    public let written: String

    public init(_ written: String) { self.written = written }

    /// The text, without its quotes where it is quoted.
    public var text: String {
        let bytes = Array(written.utf8)
        let quote = UInt8(ascii: "\"")
        guard bytes.count >= 2, bytes.first == quote, bytes.last == quote else { return written }
        return String(decoding: bytes[1..<(bytes.count - 1)], as: UTF8.self)
    }

    public var description: String { "AttributeValue(\(written.utf8.count) bytes)" }

    /// What a value reads as, by each type of RFC 8216, section 4.2: `nil`
    /// where it is not of that type.
    public struct Readings: Sendable, Hashable, Redacting {
        /// A width and a height.
        public struct Resolution: Sendable, Hashable {
            public let width: UInt64
            public let height: UInt64
        }

        /// The text of a quoted string.
        public let quoted: String?
        /// The items of a quoted string, parted by commas.
        public let list: [String]?
        /// An unquoted string.
        public let enumerated: String?
        public let integer: UInt64?
        /// The digits of a hexadecimal sequence, after its `0x`.
        public let hex: String?
        /// The bytes of one.
        public let hexBytes: [UInt8]?
        public let float: Double?
        /// The same, with a `-` before it where it is negative.
        public let signedFloat: Double?
        public let resolution: Resolution?

        /// The names of the types it reads as.
        public var description: String {
            let held = [
                ("quoted", quoted != nil), ("list", list != nil), ("enumerated", enumerated != nil),
                ("integer", integer != nil), ("hex", hex != nil), ("float", float != nil),
                ("signedFloat", signedFloat != nil), ("resolution", resolution != nil),
            ]
            return "Readings(\(held.filter { $0.1 }.map { $0.0 }.joined(separator: ", ")))"
        }
    }

    /// The value by each type it reads as, `nil` where it is no attribute's
    /// value.
    public func readings() throws -> Readings? {
        try writtenReadings().unlessNull.map { try Readings(read: $0) }
    }

    /// The readings, as every language's vectors write them.
    package func writtenReadings() throws -> JSON {
        let given = Array(written.utf8)
        return try engine.json { frame in
            lunarlight_hls_value(given, given.count, &frame.buffer, &frame.failure)
        }
    }
}

extension AttributeValue.Readings {
    /// The readings the engine wrote, each null where the value is not of the
    /// type.
    init(read: JSON) throws {
        let sides = try read.nullable("resolution", \.asTexts)
        self.resolution = try sides.map { sides in
            guard sides.count == 2, let width = UInt64(sides[0]), let height = UInt64(sides[1]) else {
                throw EngineError.broken("the engine read a resolution of no width and height")
            }
            return Resolution(width: width, height: height)
        }
        self.quoted = try read.nullable("quoted", \.asText)
        self.list = try read.nullable("list", \.asTexts)
        self.enumerated = try read.nullable("enumerated", \.asText)
        self.integer = try read.nullable("integer", \.asDigits)
        self.hex = try read.nullable("hex", \.asText)
        self.hexBytes = try read.nullable("hex_bytes") { $0.asText.flatMap(Self.bytes) }
        self.float = try read.nullable("float") { $0.asText.flatMap(Self.number) }
        self.signedFloat = try read.nullable("signed_float") { $0.asText.flatMap(Self.number) }
    }

    /// The number a playlist writes, which may leave out the digits before its
    /// point or after it, where Swift reads neither.
    private static func number(_ text: String) -> Double? {
        let isNegative = text.hasPrefix("-")
        let magnitude = isNegative ? String(text.dropFirst()) : text
        let whole = "0" + magnitude + (magnitude.contains(".") ? "0" : "")
        guard let read = Double(whole) else { return nil }
        return isNegative ? -read : read
    }

    /// The bytes that pairs of hexadecimal digits write, `nil` where a digit
    /// is none or is alone.
    private static func bytes(_ text: String) -> [UInt8]? {
        let digits = text.map(\.hexDigitValue)
        guard digits.count.isMultiple(of: 2) else { return nil }
        var out: [UInt8] = []
        for at in stride(from: 0, to: digits.count, by: 2) {
            guard let high = digits[at], let low = digits[at + 1] else { return nil }
            out.append(UInt8(high << 4 | low))
        }
        return out
    }
}
