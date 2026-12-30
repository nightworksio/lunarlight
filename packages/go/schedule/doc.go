// Package schedule says when a cron expression or an interval fires and
// whether a quiet window holds, with the engine of the Rust crate
// lunarlight-schedule.
//
// [ReadCron] reads a cron expression, and [Interval] the instants an
// interval fires at, which no zone has a say in. A [Zone], by its name in
// the time zone database the engine carries or from its file, answers when
// an expression fires on its wall clock, the stretch of a quiet window an
// instant is in or comes before, and the instant a time on its wall clock
// stands for, every gap and fold of its clocks as the engine reads them.
//
// Every instant is the RFC 3339 text of one, which keeps a precision past
// what is asked. What the engine refuses is an [*Error], whose kind every
// language shares, with the field of the expression it is about, and the
// message quotes nothing of the text.
package schedule
