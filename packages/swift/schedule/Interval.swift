import CLunarlight
import Foundation
import Lunarlight

/// An instant every so many minutes: each that is a whole number of them after
/// 1 January 1970 at midnight in UTC, so that every process names the same
/// ones.
///
/// It is for what a cron expression cannot say, whose steps start over each
/// hour, and it reads no wall clock: a time of day is a ``Schedule``'s.
public struct Interval: Sendable, Hashable, CustomStringConvertible {
    /// The most minutes between two instants: those of 365 days.
    public static let mostMinutes = 525_600

    /// How many minutes are between two instants.
    public let minutes: Int

    /// An instant every `minutes` minutes, from 1 to ``mostMinutes``.
    ///
    /// - Throws: ``ScheduleError`` of kind `interval`.
    public init(minutes: Int) throws {
        _ = try Interval.fires(every: minutes, after: Date(timeIntervalSince1970: 0), count: 0)
        self.minutes = minutes
    }

    /// The first instant after `after`, `nil` where there is none before the
    /// end of the year 9999.
    public func next(after: Date) throws -> Date? { try fires(after: after, count: 1).first }

    /// The first `count` instants after `after`, in order.
    ///
    /// - Throws: ``EngineError`` of kind `request` for more than
    ///   ``Schedule/most``.
    public func fires(after: Date, count: Int) throws -> [Date] {
        try Interval.fires(every: minutes, after: after, count: count)
    }

    private static func fires(every minutes: Int, after: Date, count: Int) throws -> [Date] {
        let asked: JSON = [
            "minutes": .whole(minutes), "after": .text(Instant.written(after)), "count": .whole(max(count, 0)),
        ]
        let given = asked.bytes
        let read = try refusing {
            try engine.json { frame in
                lunarlight_schedule_interval(given, given.count, &frame.buffer, &frame.failure)
            }
        }
        return try read.needed(\.asTexts).map(moment)
    }

    public var description: String { "Interval(\(minutes) minutes)" }
}
