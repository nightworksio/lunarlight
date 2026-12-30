// Package http holds byte ranges, a Range and a Content-Range, with the
// engine of the Rust crate lunarlight-http: the part of it the engine
// carries in every language.
//
// [WriteRange] writes the value of a Range and [ReadRange] reads one,
// [ReadContentRange] reads a Content-Range, [AnswerRange] says how a
// server answers a request for a range of a whole of known length, and
// [ReceivedRange] holds what came back to what was asked for. A field that
// cannot be read is a [*RangeError], and an answer that is not what was
// asked for a [*PartError], each by a kind every language shares.
//
// Only the header the engine reads is handed to it, Range or
// Content-Range: another may hold a credential. Every position and length
// is a whole number of 64 bits, and the most ranges one Range is read or
// written with is [MostRanges].
package http
