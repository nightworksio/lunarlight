import CLunarlight
import Foundation
import Lunarlight

/// A time zone, as the engine reads a wall clock in it. Make it once and keep
/// it.
public struct Zone: Sendable, CustomStringConvertible {
    /// What a time on a wall clock stands for where the clocks skip it.
    public enum Gap: String, Sendable, CaseIterable {
        /// The instant the clocks jump over it, as a schedule reads it.
        case jump
        /// As far past the jump as it is past the start of the gap, as a
        /// calendar's events are placed.
        case shift
    }

    let handle: Handle

    /// The zone the time zone database names `name`, such as
    /// `Europe/Amsterdam`, by the database the engine carries: every device
    /// then reads the same rules, whatever its system holds.
    ///
    /// - Throws: ``EngineError`` of kind `request` where it names none.
    public init(named name: String) throws {
        let given = Array(name.utf8)
        self.handle = try engine.made(freedBy: lunarlight_zone_free) { frame in
            lunarlight_zone_named(given, given.count, &frame.handle, &frame.failure)
        }
    }

    /// The zone whose file in the time zone database, in the format of RFC
    /// 9636, is `bytes`.
    ///
    /// - Throws: ``EngineError`` of kind `request` where they are none.
    public init(tzif bytes: [UInt8]) throws {
        self.handle = try engine.made(freedBy: lunarlight_zone_free) { frame in
            lunarlight_zone_tzif(bytes, bytes.count, &frame.handle, &frame.failure)
        }
    }

    /// The zone `zone` is, by its name, such as `TimeZone.current`.
    ///
    /// - Throws: ``EngineError`` of kind `request` for one the database does
    ///   not name, such as an offset alone.
    public init(_ zone: TimeZone) throws { try self.init(named: zone.identifier) }

    /// The instant `wall`, a time on the zone's wall clock written as
    /// `2026-03-29T02:30:00`, stands for, `nil` past the last instant there
    /// is.
    ///
    /// - Throws: ``EngineError`` of kind `request` where it is no such time.
    public func instant(at wall: String, _ gap: Gap = .jump) throws -> Date? {
        let placed: JSON = ["wall": .text(wall), "gap": .text(gap.rawValue)]
        let given = placed.bytes
        let read = try engine.optional(handle) { frame in
            lunarlight_schedule_instant(
                frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
        }
        return try read.map(moment)
    }

    public var description: String { "Zone" }
}

/// The instant the engine wrote.
func moment(_ written: String) throws -> Date {
    guard let read = Instant.read(written) else {
        throw EngineError.broken("the engine wrote an instant that is not RFC 3339")
    }
    return read
}
