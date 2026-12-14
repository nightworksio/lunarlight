// Package problem writes a problem as its RFC 9457 document, with the
// code a registry declares for it, says problems once with how often they
// came, and tells how often to try and how long to wait in between, with
// the engine of the Rust crate lunarlight-problem.
//
// A code is declared once, for as long as the program runs, and so it is
// in the engine: each declaration a [Problem] is written with is kept once
// for as long as the process runs, and a problem of the same declaration
// is of the same code. A code that does not explain itself, as [Explained]
// reads one, is refused.
package problem
