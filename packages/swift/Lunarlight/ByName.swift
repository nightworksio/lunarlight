/// Values, each by its name.
///
/// It is read and written as a dictionary is, and tells two names apart by
/// their bytes, as the engine does: `String` takes an accented letter and the
/// letter followed by its accent for one, so a dictionary by `String` would
/// keep one of the two.
public struct ByName<Value>: Sequence, ExpressibleByDictionaryLiteral {
    private var held: [Name: Value]

    /// No values.
    public init() { self.held = [:] }

    /// The values of `named`, such as a dictionary: the last, where a name is
    /// there twice.
    public init(_ named: some Sequence<(key: String, value: Value)>) {
        self.init()
        for (name, value) in named { self[name] = value }
    }

    public init(dictionaryLiteral named: (String, Value)...) {
        self.init()
        for (name, value) in named { self[name] = value }
    }

    /// The value of `name`, `nil` where there is none.
    public subscript(name: String) -> Value? {
        get { held[Name(text: name)] }
        set { held[Name(text: name)] = newValue }
    }

    public var count: Int { held.count }

    public var isEmpty: Bool { held.isEmpty }

    /// The names, in the order of their bytes.
    public var names: [String] {
        held.keys.map(\.text).sorted { $0.utf8.lexicographicallyPrecedes($1.utf8) }
    }

    /// Each name with its value, in no order of their own.
    public func makeIterator() -> AnyIterator<(key: String, value: Value)> {
        var each = held.makeIterator()
        return AnyIterator { each.next().map { (key: $0.key.text, value: $0.value) } }
    }
}

/// A name, equal to one of the same bytes alone.
private struct Name: Hashable, Sendable {
    let text: String

    static func == (one: Name, other: Name) -> Bool { one.text.utf8.elementsEqual(other.text.utf8) }

    func hash(into hasher: inout Hasher) {
        for byte in text.utf8 { hasher.combine(byte) }
    }
}

extension ByName: Sendable where Value: Sendable {}

extension ByName: Equatable where Value: Equatable {}

extension ByName: Hashable where Value: Hashable {}

extension ByName: CustomStringConvertible {
    /// Each name with its value, as a dictionary shows them.
    public var description: String {
        let each = names.map { name in "\(name): \(self[name].map { "\($0)" } ?? "")" }
        return "[\(each.isEmpty ? ":" : each.joined(separator: ", "))]"
    }
}
