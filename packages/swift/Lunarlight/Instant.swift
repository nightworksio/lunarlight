import Foundation

/// An instant as the engine is handed one and as it answers one: the whole
/// milliseconds since the Unix epoch.
///
/// What is finer than a millisecond is cut one way in every language: an
/// instant something is asked at toward the past, and one something is kept
/// until to the next millisecond, so that nothing is forgotten early.
package enum Instant {
    /// The first instant the engine holds.
    package static let first: Int64 = -377_705_023_201_000
    /// The last instant the engine holds.
    package static let last: Int64 = 253_402_207_200_999

    /// The instant something is asked at, such as the one a clock tells.
    ///
    /// - Throws: ``EngineError`` of kind `request` for one the engine does
    ///   not hold.
    package static func asked(at date: Date) throws -> Int64 {
        let cut = milliseconds(date).rounded(.down)
        // Not a number is in no range.
        guard cut >= Double(first), cut <= Double(last) else {
            throw EngineError.unreadable("the instant is before the first the engine holds or after the last")
        }
        return Int64(cut)
    }

    /// The instant something is kept until, such as the one a secret expires
    /// at: the first the engine holds for one before it, and the last for one
    /// after it, or for one that is no number.
    package static func kept(until date: Date) -> Int64 {
        let cut = milliseconds(date).rounded(.up)
        if cut < Double(first) { return first }
        return cut < Double(last) ? Int64(cut) : last
    }

    /// The same, as a request writes it.
    package static func written(at date: Date) throws -> JSON { ["milliseconds": .whole(try asked(at: date))] }

    /// The instant `milliseconds` after the Unix epoch.
    package static func date(_ milliseconds: Int64) -> Date {
        Date(timeIntervalSince1970: Double(milliseconds) / 1000)
    }

    /// The milliseconds since the Unix epoch. A `Date` is a double of seconds,
    /// which holds few milliseconds exactly: one it cannot tell from a whole
    /// millisecond, or that is within half a microsecond of it, is that one,
    /// as it would be cut to the one beside it otherwise.
    private static func milliseconds(_ date: Date) -> Double {
        let seconds = date.timeIntervalSince1970
        let given = seconds * 1000
        let whole = given.rounded()
        return abs(given - whole) <= max(seconds.ulp * 2000, 0.0005) ? whole : given
    }
}

extension Duration {
    /// The whole seconds, those of a duration below none among them, and
    /// what is left dropped.
    package var wholeSeconds: Int64 { components.seconds }

    /// The whole seconds that hold it: a part of one is cut up to the next, so
    /// that what is kept for it is not let go early.
    ///
    /// - Throws: ``EngineError`` of kind `request` for a duration below none.
    package func heldSeconds() throws -> UInt64 {
        guard components.seconds >= 0, components.attoseconds >= 0 else {
            throw EngineError.unreadable("a length of time is below none")
        }
        return UInt64(components.seconds) + (components.attoseconds > 0 ? 1 : 0)
    }

    /// The whole milliseconds, none for a duration below none, and the most
    /// there are for one too long to count them.
    package var wholeMillis: Int64 {
        guard components.seconds >= 0, components.attoseconds >= 0 else { return 0 }
        let (seconds, past) = components.seconds.multipliedReportingOverflow(by: 1000)
        let (whole, beyond) = seconds.addingReportingOverflow(components.attoseconds / 1_000_000_000_000_000)
        return past || beyond ? Int64.max : whole
    }
}
