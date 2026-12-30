# Answered by the crate alone

The TypeScript package counts days in doubles, so it answers the counts
of the years within 24 trillion of the year 0, every one below 2⁵³, and
refuses a count past them with a `RangeError`.

`lunarlight-calendar` counts in an `i64` and answers the dates of those
counts exactly. No other implementation carries them, so each passes
over every vector below this directory.
