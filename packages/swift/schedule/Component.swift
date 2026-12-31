// `LunarlightSchedule`: when a cron expression or an interval fires, and
// whether quiet hours hold. An expression and the hours are read on the wall
// clock of a time zone, the nights the clocks change among them, over the
// engine of the Rust crate lunarlight-schedule.
//
// A time the clocks skip happens at the instant they jump, and one they
// repeat the first time it is reached.

import Lunarlight

/// The part of the engine this module calls.
let engine = Component("schedule")

/// A text that is no expression or no window, which it holds nothing of, or
/// minutes that are no interval.
public struct ScheduleError: Refusal, Equatable {
    /// Why, by the name every language shares, such as `out_of_bounds`,
    /// `never` or `window`.
    public let kind: String
    public let message: String
    /// The field of the expression it is about: `minute`, `hour`, `day`,
    /// `month` or `weekday`.
    public let field: String?
    public let said: JSON?
}

/// What `work` answers, a refusal of the engine's as a ``ScheduleError``.
func refusing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError where !said.isEveryones {
        throw ScheduleError(
            kind: said.kind, message: said.message, field: try said.detail.omissible("field", \.asText),
            said: said.said)
    }
}
