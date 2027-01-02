import CLunarlight
import Foundation
import Lunarlight

/// The hours somebody is not to be disturbed in, read on the wall clock of
/// their zone.
public struct QuietHours: Sendable, CustomStringConvertible {
    /// One unbroken stretch of the hours.
    public struct Stretch: Sendable, Hashable {
        /// The first instant in it.
        public let start: Date
        /// The first instant after it.
        public let end: Date
        /// Whether the instant it was asked for is in it, rather than before
        /// it.
        public let isHeld: Bool
    }

    private let window: String
    private let isWeekly: Bool
    public let zone: Zone

    /// The hours as every language writes them.
    public let description: String

    /// The hours of every day `window` writes, as `22:00-07:00`: into the next
    /// day where the end is before the start.
    ///
    /// - Throws: ``ScheduleError``.
    public init(_ window: String, in zone: Zone) throws {
        _ = try QuietHours.asked(window, false, zone, [])
        self.window = window
        self.isWeekly = false
        self.zone = zone
        self.description = window
    }

    /// The hours of chosen days of the week, as `Mon-Fri 22:00-07:00;
    /// Sat-Sun`. Parts that touch are one stretch.
    ///
    /// - Throws: ``ScheduleError``.
    public init(weekly window: String, in zone: Zone) throws {
        let read = try QuietHours.asked(window, true, zone, [])
        let written = try read.needed("written", \.asText)
        self.window = window
        self.isWeekly = true
        self.zone = zone
        self.description = written
    }

    /// What the engine answers of each of `moments`.
    private static func asked(_ window: String, _ isWeekly: Bool, _ zone: Zone, _ moments: [Date]) throws -> JSON {
        let listed = try moments.map(Instant.written(at:))
        let asked: JSON = ["window": .text(window), "at": .list(listed)]
        let given = asked.bytes
        return try refusing {
            try engine.json(zone.handle) { frame -> LunarlightStatus in
                if isWeekly {
                    return lunarlight_schedule_weekly(
                        frame.lend(zone.handle), given, given.count, &frame.buffer, &frame.failure)
                }
                return lunarlight_schedule_quiet(
                    frame.lend(zone.handle), given, given.count, &frame.buffer, &frame.failure)
            }
        }
    }

    /// The stretch each of `moments` is in, or the next one, `nil` where there
    /// is none to come before the end of the year 9999.
    public func stretches(at moments: [Date]) throws -> [Stretch?] {
        let read = try QuietHours.asked(window, isWeekly, zone, moments)
        return try Stretch.each(isWeekly ? read.member("stretches") : read, of: moments.count)
    }

    /// The stretch `date` is in, or the next one.
    public func stretch(at date: Date) throws -> Stretch? { try stretches(at: [date])[0] }

    /// Whether `date` is in the hours.
    public func hold(_ date: Date) throws -> Bool { try stretch(at: date)?.isHeld ?? false }

    /// Where `date` is in the hours, when they end: the instant something held
    /// back for them may go.
    public func end(at date: Date) throws -> Date? {
        guard let stretch = try self.stretch(at: date), stretch.isHeld else { return nil }
        return stretch.end
    }
}

extension QuietHours.Stretch {
    /// The stretch of each of `count` moments the engine was asked about,
    /// `nil` where neither end of one is there and nothing is held: a stretch
    /// that cannot be read is not taken for hours that do not hold.
    static func each(_ read: JSON, of count: Int) throws -> [Self?] {
        let stretches = try read.needed(\.items)
        guard stretches.count == count else {
            throw EngineError.broken("the engine answered another number of stretches than were asked for")
        }
        return try stretches.map { one in
            let held = try one.needed("holds", \.asBool)
            switch (try one.nullable("start", \.asInstant), try one.nullable("end", \.asInstant)) {
            case (let start?, let end?): return Self(start: start, end: end, isHeld: held)
            case (nil, nil) where !held: return nil
            default: throw EngineError.broken("the engine answered a stretch without both its ends")
            }
        }
    }
}
