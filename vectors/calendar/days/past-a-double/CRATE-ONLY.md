# Answered by the crate alone

The TypeScript package counts days in doubles, so it answers the years
within 24 trillion of the year 0, whose every day is counted below 2⁵³,
and refuses the years past them with a `RangeError`.

`lunarlight-calendar` counts in an `i64`: it answers the years past
them exactly, and where a count meets the bound of an `i64` it
saturates there, as `saturating.json` holds. No other implementation
carries those counts, so each passes over every vector below this
directory.
