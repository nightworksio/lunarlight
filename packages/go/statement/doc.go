// Package statement reads a bank's export, MT940, CAMT.053, CODA, a bank's
// CSV or PayPal's, with the engine of the Rust crate lunarlight-statement.
//
// [Detect] tells the format of a file from its bytes, and [Read] reads
// every statement of it, with the check of each: whether its opening
// balance and its entries add up to its closing balance. A statement that
// does not add up is read all the same, and the difference is part of the
// answer. A file that cannot be read is an [*UnreadableError], whose kind
// every language shares and whose message carries a line or a limit, never
// the content of the file.
//
// The year a file is read in is given, which settles a two-digit year: a
// component reads no clock. The limits on a file's size, its lines and its
// fields are the reader's own unless [Options] names them.
package statement
