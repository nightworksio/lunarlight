import Foundation

// How a module reads what the engine answers. An answer that is not what it
// should be throws, and never reads as the mild case: that nothing was found,
// that there is no limit, that an address is held to nothing. So each member
// is read as one of three, by what the engine writes: one that is always
// there, one that may be null, and one that may be left out.

extension JSON {
    /// What `read` finds in the value.
    package func needed<Found>(_ read: (JSON) -> Found?) throws -> Found {
        guard let found = read(self) else {
            throw EngineError.broken("the engine answered what cannot be read")
        }
        return found
    }

    /// The member `name`, which is always there.
    package func member(_ name: String) throws -> JSON {
        guard let member = self[name] else { throw JSON.unread(name) }
        return member
    }

    /// What `read` finds in the member `name`, which is always there.
    package func needed<Found>(_ name: String, _ read: (JSON) -> Found?) throws -> Found {
        guard let found = read(try member(name)) else { throw JSON.unread(name) }
        return found
    }

    /// The same of a member that is always there and may be null, which
    /// alone is `nil`.
    package func nullable<Found>(_ name: String, _ read: (JSON) -> Found?) throws -> Found? {
        guard let member = try member(name).unlessNull else { return nil }
        guard let found = read(member) else { throw JSON.unread(name) }
        return found
    }

    /// The same of a member the engine leaves out where it has nothing to
    /// say, which alone is `nil`.
    package func omissible<Found>(_ name: String, _ read: (JSON) -> Found?) throws -> Found? {
        guard members != nil else { throw JSON.unread(name) }
        guard let member = self[name] else { return nil }
        guard let found = read(member) else { throw JSON.unread(name) }
        return found
    }

    /// Names the member and never what it holds, which may be a secret.
    private static func unread(_ name: String) -> EngineError {
        .broken("the engine answered no \(name) that can be read")
    }

    /// The value, `nil` where it is null.
    package var unlessNull: JSON? {
        if case .null = self { return nil }
        return self
    }

    /// The pairs of a list of nothing but pairs of texts.
    package var asPairs: [(name: String, value: String)]? {
        guard let items else { return nil }
        var pairs: [(name: String, value: String)] = []
        pairs.reserveCapacity(items.count)
        for item in items {
            guard let texts = item.asTexts, texts.count == 2 else { return nil }
            pairs.append((name: texts[0], value: texts[1]))
        }
        return pairs
    }

    /// The headers of a list of them, each a pair of texts.
    package var asHeaders: [HeaderField]? { asPairs?.map { HeaderField($0.name, $0.value) } }

    /// The whole numbers of a list of nothing else.
    package var asInts: [Int]? {
        guard let items else { return nil }
        let numbers = items.compactMap(\.asInt)
        return numbers.count == items.count ? numbers : nil
    }

    /// The number a text writes in decimal digits, as the engine writes one
    /// past what a double holds.
    package var asDigits: UInt64? { asText.flatMap { UInt64($0) } }

    /// The bytes a text writes in base64.
    package var asBase64: [UInt8]? { asText.flatMap { Data(base64Encoded: $0) }.map { Array($0) } }

    /// The instant the engine answers.
    package var asInstant: Date? {
        guard case .number(let written)? = self["milliseconds"] else { return nil }
        return Int64(written.description).map(Instant.date)
    }

    /// The instants of a list of nothing else.
    package var asInstants: [Date]? {
        guard let items else { return nil }
        let instants = items.compactMap(\.asInstant)
        return instants.count == items.count ? instants : nil
    }

    /// The value a text names, of a type whose values have names.
    package func asOne<Named: RawRepresentable<String>>(of _: Named.Type) -> Named? {
        asText.flatMap(Named.init(rawValue:))
    }
}
