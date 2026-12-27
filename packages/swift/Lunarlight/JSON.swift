/// A value of JSON.
///
/// A number is kept as the text that writes it, so an amount past what a
/// `Double` holds keeps its digits, and an object keeps the order of its
/// members. A name is compared by its bytes, where Swift's `String` would
/// take two spellings of one accented letter for the same name.
public enum JSON: Sendable, Hashable {
    case null
    case bool(Bool)
    case number(Number)
    case text(String)
    case list([JSON])
    case object([Member])

    /// A number, as the text that writes it.
    public struct Number: Sendable, Hashable, CustomStringConvertible {
        /// The text, which is a number of JSON.
        public let description: String

        /// The number `text` writes.
        ///
        /// - Throws: ``EngineError`` of kind `request` for a text that is no
        ///   number of JSON: it is written as it is, so any other would write
        ///   another value than the one asked.
        public init(_ text: String) throws {
            let given = Array(text.utf8)
            guard case .number(let read)? = try? JSON(reading: given), read.description.utf8.count == given.count
            else { throw EngineError.unreadable("the text writes no number of JSON") }
            self = read
        }

        /// The number a text writes that is one already.
        fileprivate init(written: String) { self.description = written }
    }

    /// A member of an object.
    public struct Member: Sendable, Hashable {
        public let name: String
        public let value: JSON

        public init(_ name: String, _ value: JSON) {
            self.name = name
            self.value = value
        }
    }

    /// The value `bytes` write, one of JSON and nothing after it.
    ///
    /// - Throws: ``EngineError`` of kind `request` where they are none, or
    ///   nest deeper than 512 lists and objects.
    public init(reading bytes: [UInt8]) throws {
        try self.init(reading: bytes, deepest: JSON.deepest)
    }

    /// How deep a value is read, unless a reader says another: a value holds
    /// the ones in it, and is let go of a level at a time on the stack.
    package static let deepest = 512

    package init(reading bytes: [UInt8], deepest: Int) throws {
        var reader = JSONReader(bytes)
        self = try reader.whole(deepest: deepest)
    }

    // MARK: Asking a value

    /// The member `name` of an object: the last, where it is written twice,
    /// and `nil` where there is none or the value is no object.
    public subscript(name: String) -> JSON? {
        guard case .object(let members) = self else { return nil }
        return members.last { $0.name.utf8.elementsEqual(name.utf8) }?.value
    }

    /// The text, where it is one.
    public var asText: String? {
        guard case .text(let text) = self else { return nil }
        return text
    }

    /// The flag, where it is one.
    public var asBool: Bool? {
        guard case .bool(let flag) = self else { return nil }
        return flag
    }

    /// The whole number, where it is one that an `Int` holds.
    public var asInt: Int? {
        guard case .number(let number) = self else { return nil }
        return Int(number.description)
    }

    /// The items, where it is a list.
    public var items: [JSON]? {
        guard case .list(let items) = self else { return nil }
        return items
    }

    /// The members, where it is an object.
    public var members: [Member]? {
        guard case .object(let members) = self else { return nil }
        return members
    }

    /// The texts of a list of nothing else.
    package var asTexts: [String]? {
        guard let items else { return nil }
        var texts: [String] = []
        texts.reserveCapacity(items.count)
        for item in items {
            guard let text = item.asText else { return nil }
            texts.append(text)
        }
        return texts
    }

    // MARK: Making one

    /// A whole number.
    public static func whole(_ whole: some BinaryInteger) -> JSON { .number(Number(written: String(whole))) }

    /// A number, `nil` for one that is not finite: JSON has none for those.
    package static func double(_ value: Double) -> JSON? {
        value.isFinite ? .number(Number(written: String(value))) : nil
    }

    /// A list of texts.
    package static func texts(_ texts: [String]) -> JSON { .list(texts.map { JSON.text($0) }) }

    /// The text, or `null` where there is none.
    package static func optional(_ text: String?) -> JSON { text.map { JSON.text($0) } ?? JSON.null }

    // MARK: Equality

    /// Whether both write one value: a text and a name by their bytes, a
    /// number by the text that writes it, and an object by its members,
    /// whatever their order.
    public static func == (one: JSON, other: JSON) -> Bool {
        switch (one, other) {
        case (.null, .null): return true
        case (.bool(let one), .bool(let other)): return one == other
        case (.number(let one), .number(let other)): return one == other
        case (.text(let one), .text(let other)): return one.utf8.elementsEqual(other.utf8)
        case (.list(let one), .list(let other)): return one == other
        case (.object(let one), .object(let other)):
            return one.count == other.count
                && one.allSatisfy { member in
                    other.contains { $0.name.utf8.elementsEqual(member.name.utf8) && $0.value == member.value }
                }
        default: return false
        }
    }

    public func hash(into hasher: inout Hasher) {
        switch self {
        case .null: hasher.combine(0)
        case .bool(let flag): hasher.combine(flag)
        case .number(let number): hasher.combine(number)
        case .text(let text): hasher.combine(Array(text.utf8))
        case .list(let items): hasher.combine(items)
        // The members are equal in any order, so their count alone is told.
        case .object(let members): hasher.combine(members.count)
        }
    }

    // MARK: Writing

    /// The value as JSON writes it, with nothing between its tokens.
    public var written: String { String(decoding: bytes, as: UTF8.self) }

    /// The bytes of ``written``.
    package var bytes: [UInt8] {
        var out: [UInt8] = []
        write(into: &out)
        return out
    }

    /// The bytes of an object, with one more member whose value is `raw` as
    /// it is: JSON somebody else wrote, whose repeated names and spelling
    /// are the engine's to judge.
    ///
    /// - Throws: ``EngineError`` of kind `request` where `raw` is not one
    ///   value of JSON, which would write another request than the one asked.
    package func bytes(adding name: String, raw: [UInt8]) throws -> [UInt8] {
        var reader = JSONReader(raw)
        try reader.check()
        var out = bytes
        out.removeLast()
        if members?.isEmpty == false { out.append(UInt8(ascii: ",")) }
        JSON.write(text: name, into: &out)
        out.append(UInt8(ascii: ":"))
        out.append(contentsOf: raw)
        out.append(UInt8(ascii: "}"))
        return out
    }

    private func write(into out: inout [UInt8]) {
        switch self {
        case .null: out.append(contentsOf: "null".utf8)
        case .bool(let flag): out.append(contentsOf: (flag ? "true" : "false").utf8)
        case .number(let number): out.append(contentsOf: number.description.utf8)
        case .text(let text): JSON.write(text: text, into: &out)
        case .list(let items):
            out.append(UInt8(ascii: "["))
            for (at, item) in items.enumerated() {
                if at > 0 { out.append(UInt8(ascii: ",")) }
                item.write(into: &out)
            }
            out.append(UInt8(ascii: "]"))
        case .object(let members):
            out.append(UInt8(ascii: "{"))
            for (at, member) in members.enumerated() {
                if at > 0 { out.append(UInt8(ascii: ",")) }
                JSON.write(text: member.name, into: &out)
                out.append(UInt8(ascii: ":"))
                member.value.write(into: &out)
            }
            out.append(UInt8(ascii: "}"))
        }
    }

    private static let digits = Array("0123456789abcdef".utf8)

    private static func write(text: String, into out: inout [UInt8]) {
        out.append(UInt8(ascii: "\""))
        for byte in text.utf8 {
            switch byte {
            case UInt8(ascii: "\""), UInt8(ascii: "\\"):
                out.append(UInt8(ascii: "\\"))
                out.append(byte)
            case 0..<0x20:
                out.append(contentsOf: "\\u00".utf8)
                out.append(digits[Int(byte >> 4)])
                out.append(digits[Int(byte & 0x0F)])
            default:
                out.append(byte)
            }
        }
        out.append(UInt8(ascii: "\""))
    }
}

extension JSON: ExpressibleByStringLiteral, ExpressibleByBooleanLiteral, ExpressibleByIntegerLiteral,
    ExpressibleByArrayLiteral, ExpressibleByDictionaryLiteral, ExpressibleByNilLiteral
{
    public init(stringLiteral text: String) { self = .text(text) }
    public init(booleanLiteral flag: Bool) { self = .bool(flag) }
    public init(integerLiteral whole: Int) { self = .whole(whole) }
    public init(arrayLiteral items: JSON...) { self = .list(items) }
    public init(dictionaryLiteral members: (String, JSON)...) {
        self = .object(members.map { Member($0.0, $0.1) })
    }
    public init(nilLiteral _: ()) { self = .null }
}

/// Reads JSON, RFC 8259's and nothing beside it, a value at a time and with
/// no call for each level it nests to, so no text runs the stack out.
package struct JSONReader {
    private let bytes: [UInt8]
    private var at = 0

    package init(_ bytes: [UInt8]) { self.bytes = bytes }

    /// A list or an object that is not closed yet.
    private struct Open {
        var items: [JSON] = []
        var members: [JSON.Member] = []
        /// The name of the member being read, `nil` in a list.
        var name: String?
    }

    /// The one value the bytes write.
    package mutating func whole(deepest: Int) throws -> JSON {
        let read = try value(keeping: true, deepest: deepest)
        try end()
        return read
    }

    /// Reads the one value the bytes write, and keeps nothing of it.
    package mutating func check() throws {
        _ = try value(keeping: false, deepest: Int.max)
        try end()
    }

    /// The bytes of each member of the one object the bytes write, as they
    /// stand, by its name.
    package mutating func slices() throws -> [(name: String, value: [UInt8])] {
        var found: [(name: String, value: [UInt8])] = []
        space()
        guard take("{") else { throw refused() }
        space()
        if !take("}") {
            repeat {
                space()
                let name = try string()
                space()
                guard take(":") else { throw refused() }
                space()
                let start = at
                _ = try value(keeping: false, deepest: Int.max)
                found.append((name, Array(bytes[start..<at])))
                space()
            } while take(",")
            guard take("}") else { throw refused() }
        }
        try end()
        return found
    }

    private func refused() -> EngineError {
        .unreadable("the text is not JSON at its byte \(at)")
    }

    private mutating func end() throws {
        space()
        guard at == bytes.count else { throw refused() }
    }

    private var next: UInt8? { at < bytes.count ? bytes[at] : nil }

    private mutating func take(_ wanted: Unicode.Scalar) -> Bool {
        guard next == UInt8(ascii: wanted) else { return false }
        at += 1
        return true
    }

    private mutating func space() {
        while let byte = next, byte == 0x20 || byte == 0x0A || byte == 0x0D || byte == 0x09 { at += 1 }
    }

    /// The value that starts here. Where nothing is kept, `null` stands for
    /// whatever it is.
    private mutating func value(keeping: Bool, deepest: Int) throws -> JSON {
        var open: [Open] = []
        while true {
            space()
            var done: JSON
            if take("[") {
                space()
                if !take("]") {
                    guard open.count < deepest else { throw deep(deepest) }
                    open.append(Open())
                    continue
                }
                done = .list([])
            } else if take("{") {
                space()
                if !take("}") {
                    guard open.count < deepest else { throw deep(deepest) }
                    open.append(Open(name: try member()))
                    continue
                }
                done = .object([])
            } else {
                done = try plain()
            }
            // The value is a part of the one around it, which it may close.
            while let last = open.indices.last {
                if keeping {
                    if let name = open[last].name {
                        open[last].members.append(JSON.Member(name, done))
                    } else {
                        open[last].items.append(done)
                    }
                }
                space()
                let isObject = open[last].name != nil
                if take(",") {
                    if isObject {
                        space()
                        open[last].name = try member()
                    }
                    break
                }
                guard take(isObject ? "}" : "]") else { throw refused() }
                let closed = open.removeLast()
                done = isObject ? .object(closed.members) : .list(closed.items)
            }
            if open.isEmpty { return done }
        }
    }

    private func deep(_ deepest: Int) -> EngineError {
        .unreadable("the JSON nests deeper than \(deepest)")
    }

    /// The name of a member, and the colon after it.
    private mutating func member() throws -> String {
        let name = try string()
        space()
        guard take(":") else { throw refused() }
        return name
    }

    /// A value that holds no other.
    private mutating func plain() throws -> JSON {
        switch next {
        case UInt8(ascii: "\""): return .text(try string())
        case UInt8(ascii: "t"): return try word("true", .bool(true))
        case UInt8(ascii: "f"): return try word("false", .bool(false))
        case UInt8(ascii: "n"): return try word("null", .null)
        default: return try number()
        }
    }

    private mutating func word(_ word: String, _ value: JSON) throws -> JSON {
        for byte in word.utf8 {
            guard next == byte else { throw refused() }
            at += 1
        }
        return value
    }

    /// Passes over the digits here, and says how many there were.
    private mutating func digits() -> Int {
        let start = at
        while let byte = next, byte >= UInt8(ascii: "0"), byte <= UInt8(ascii: "9") { at += 1 }
        return at - start
    }

    private mutating func number() throws -> JSON {
        let start = at
        _ = take("-")
        if !take("0") {
            guard digits() > 0 else { throw refused() }
        }
        if take(".") {
            guard digits() > 0 else { throw refused() }
        }
        if take("e") || take("E") {
            if !take("+") { _ = take("-") }
            guard digits() > 0 else { throw refused() }
        }
        return .number(JSON.Number(written: String(decoding: bytes[start..<at], as: UTF8.self)))
    }

    private mutating func string() throws -> String {
        guard take("\"") else { throw refused() }
        var held: [UInt8] = []
        while let byte = next {
            at += 1
            switch byte {
            case UInt8(ascii: "\""):
                return String(decoding: held, as: UTF8.self)
            case UInt8(ascii: "\\"):
                try escape(into: &held)
            case 0..<0x20:
                throw refused()
            default:
                held.append(byte)
            }
        }
        throw refused()
    }

    private mutating func escape(into held: inout [UInt8]) throws {
        guard let byte = next else { throw refused() }
        at += 1
        switch byte {
        case UInt8(ascii: "\""), UInt8(ascii: "\\"), UInt8(ascii: "/"): held.append(byte)
        case UInt8(ascii: "b"): held.append(0x08)
        case UInt8(ascii: "f"): held.append(0x0C)
        case UInt8(ascii: "n"): held.append(0x0A)
        case UInt8(ascii: "r"): held.append(0x0D)
        case UInt8(ascii: "t"): held.append(0x09)
        case UInt8(ascii: "u"): held.append(contentsOf: String(Character(try escaped())).utf8)
        default: throw refused()
        }
    }

    /// The character an escape of four digits writes, or two of them where
    /// it is past U+FFFF. Half of such a pair alone writes none, and is read
    /// as U+FFFD.
    private mutating func escaped() throws -> Unicode.Scalar {
        let first = try four()
        if first >= 0xD800, first < 0xDC00 {
            let back = at
            if take("\\"), take("u") {
                let second = try four()
                if second >= 0xDC00, second < 0xE000 {
                    let past = 0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                    return Unicode.Scalar(past) ?? "\u{FFFD}"
                }
            }
            at = back
        }
        return Unicode.Scalar(first) ?? "\u{FFFD}"
    }

    private mutating func four() throws -> UInt32 {
        var value: UInt32 = 0
        for _ in 0..<4 {
            guard let byte = next, let digit = Character(Unicode.Scalar(byte)).hexDigitValue else { throw refused() }
            at += 1
            value = value << 4 | UInt32(digit)
        }
        return value
    }
}
