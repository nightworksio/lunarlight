import Lunarlight

/// What is said of a span, a metric's point or a record under a key.
///
/// It is shown by its key, as its value has not been through a redactor.
public struct Attribute: Sendable, Hashable, Redacting {
    /// A value, or a list of one kind of value. It is shown by its kind alone.
    public enum Value: Sendable, Hashable, Redacting {
        case text(String)
        case int(Int64)
        case bool(Bool)
        /// It may be no number, or infinite.
        case double(Double)
        case texts([String])
        case ints([Int64])
        case bools([Bool])
        case doubles([Double])

        public var description: String { "Value(\(written.name))" }

        /// The member of an attribute the engine reads the value from.
        fileprivate var written: JSON.Member {
            switch self {
            case .text(let text): return JSON.Member("text", .text(text))
            case .int(let whole): return JSON.Member("int", .whole(whole))
            case .bool(let flag): return JSON.Member("bool", .bool(flag))
            case .double(let double): return JSON.Member("double", named(double))
            case .texts(let texts): return JSON.Member("texts", .texts(texts))
            case .ints(let wholes): return JSON.Member("ints", .list(wholes.map { JSON.whole($0) }))
            case .bools(let flags): return JSON.Member("bools", .list(flags.map { JSON.bool($0) }))
            case .doubles(let doubles): return JSON.Member("doubles", .list(doubles.map(named)))
            }
        }
    }

    public let key: String
    public let value: Value

    public init(_ key: String, _ value: Value) {
        self.key = key
        self.value = value
    }

    public var description: String { "Attribute(\(key))" }

    var written: JSON { .object([JSON.Member("key", .text(key)), value.written]) }
}

extension Attribute.Value: ExpressibleByStringLiteral, ExpressibleByIntegerLiteral, ExpressibleByBooleanLiteral,
    ExpressibleByFloatLiteral
{
    public init(stringLiteral text: String) { self = .text(text) }
    public init(integerLiteral whole: Int64) { self = .int(whole) }
    public init(booleanLiteral flag: Bool) { self = .bool(flag) }
    public init(floatLiteral double: Double) { self = .double(double) }
}

/// `double` as the engine reads one: a number, or the name of one JSON has no
/// number for.
private func named(_ double: Double) -> JSON {
    if let number = JSON.double(double) { return number }
    if double.isNaN { return .text("NaN") }
    return .text(double > 0 ? "Infinity" : "-Infinity")
}

extension [Attribute] {
    /// The attributes as the engine reads them.
    var written: JSON { .list(map(\.written)) }
}
