// Package cloudevents reads and writes an event as CloudEvents 1.0 writes
// one, in JSON, as a batch in JSON and over HTTP, with the engine of the
// Rust crate lunarlight-cloudevents.
//
// An [Event] is made with [New], each of its attributes held to the
// specification's rule for it, so an event there is can be written, and an
// extension nobody here knows is kept. [Binary], [Structured] and [Batched]
// write a [Message], for a request or a response alike, and [Read] reads
// one in whichever mode it came.
//
// What is no event is refused with an [*Error], which names an attribute
// and never its value. An event, its data and a message write names and
// lengths where they are printed.
//
// The trace an event is a part of is in its extensions traceparent and
// tracestate, texts as the headers of those names carry them.
package cloudevents
