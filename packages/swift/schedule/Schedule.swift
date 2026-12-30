import CLunarlight
import Foundation
import Lunarlight

/// A cron expression of five fields, or `@hourly`, `@daily`, `@midnight`,
/// `@weekly`, `@monthly`, `@yearly` or `@annually`.
public struct Cron: Sendable, Hashable, CustomStringConvertible {
    /// The expression, as it was given.
    public let description: String
    /// The values of each field, from the least, Sunday as 0.
    public let minutes: [Int]
    public let hours: [Int]
    public let days: [Int]
    public let months: [Int]
    public let weekdays: [Int]
    /// Whether a day that either the day of the month or the day of the week
    /// names is enough, which is so where both are narrowed.
    public let takesEitherDay: Bool

    /// The expression `text`.
    ///
    /// - Throws: ``ScheduleError``.
    public init(_ text: String) throws {
        let given = Array(text.utf8)
        let read = try refusing {
            try engine.json { frame in
                lunarlight_schedule_cron(given, given.count, &frame.buffer, &frame.failure)
            }
        }
        try self.init(text, read: read)
    }

    /// The expression `text`, as the engine read it.
    init(_ text: String, read: JSON) throws {
        self.description = text
        self.minutes = try read.needed("minute", \.asInts)
        self.hours = try read.needed("hour", \.asInts)
        self.days = try read.needed("day", \.asInts)
        self.months = try read.needed("month", \.asInts)
        self.weekdays = try read.needed("weekday", \.asInts)
        self.takesEitherDay = try read.needed("either_day", \.asBool)
    }
}

/// When a ``Cron`` fires, read on the wall clock of a zone.
public struct Schedule: Sendable, CustomStringConvertible {
    /// The most instants ``fires(after:count:)`` answers at once.
    public static let most = 1000

    public let cron: Cron
    public let zone: Zone

    public init(_ cron: Cron, in zone: Zone) {
        self.cron = cron
        self.zone = zone
    }

    /// The first instant it fires at after `after`, `nil` where there is none
    /// before the end of the year 9999.
    public func next(after: Date) throws -> Date? { try fires(after: after, count: 1).first }

    /// The first `count` instants it fires at after `after`, in order.
    ///
    /// - Throws: ``EngineError`` of kind `request` for more than ``most``.
    public func fires(after: Date, count: Int) throws -> [Date] {
        let firing: JSON = [
            "cron": .text(cron.description), "after": .text(Instant.written(after)), "count": .whole(max(count, 0)),
        ]
        let given = firing.bytes
        let read = try engine.json(zone.handle) { frame in
            lunarlight_schedule_fires(
                frame.lend(zone.handle), given, given.count, &frame.buffer, &frame.failure)
        }
        return try read.needed(\.asTexts).map(moment)
    }

    public var description: String { "Schedule(\(cron))" }
}
