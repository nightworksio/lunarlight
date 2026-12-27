// What a percent-encoded text stands for. A rule of an address asks for ASCII
// alone, a `/`, a `:`, an `@` or the letters of a key, and each may be written
// as an escape, as `bot<id>%3A<token>` is. So a rule reads what the text
// stands for, and what it withholds is found again in the text as written.

/// The ASCII character the escape at `at` in `text` stands for, or nothing
/// where none stands there. A byte past ASCII is a part of a character, and
/// stays an escape.
private func escape(_ text: [UInt8], _ at: Int) -> UInt8? { escapedByte(text, at).flatMap { $0 < 0x80 ? $0 : nil } }

/// The byte the escape at `at` in `text` stands for, or nothing where none
/// stands there.
func escapedByte(_ text: [UInt8], _ at: Int) -> UInt8? {
    guard at + 2 < text.count, text[at] == UInt8(ascii: "%"), let high = digit(text[at + 1]),
        let low = digit(text[at + 2])
    else { return nil }
    return high << 4 | low
}

/// The value of a hexadecimal digit.
private func digit(_ byte: UInt8) -> UInt8? {
    if isDigit(byte) { return byte - UInt8(ascii: "0") }
    let small = byte | 0x20
    return small >= UInt8(ascii: "a") && small <= UInt8(ascii: "f") ? small - UInt8(ascii: "a") + 10 : nil
}

/// What `text` stands for: each percent-encoded ASCII character as the
/// character, once, so `%253A` is `%3A`.
func standing(_ text: [UInt8]) -> [UInt8] {
    var read: [UInt8] = []
    var at = 0
    while at < text.count {
        let escaped = escape(text, at)
        read.append(escaped ?? text[at])
        at += escaped == nil ? 1 : 3
    }
    return read
}

/// Where in `text` the byte stands that is `readAt` past the one at `from`, in
/// what the text stands for.
func writtenAt(_ text: [UInt8], _ readAt: Int, from: Int = 0) -> Int {
    var at = from
    for _ in 0..<readAt { at += escape(text, at) == nil ? 1 : 3 }
    return at
}
