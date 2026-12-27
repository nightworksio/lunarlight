// What a text is cut into and read by, as the Rust crate reads one: bytes of
// UTF-8, and a character as a code point. Swift's `Character` is a cluster
// of them, which would take a line feed after a carriage return for one, and
// Swift's own classes are the Unicode of the system that runs it.

/// Where `wanted`, which holds a byte, first stands in `text` from `from` on.
func find(_ wanted: [UInt8], in text: [UInt8], from: Int = 0) -> Int? {
    guard text.count >= wanted.count, from <= text.count - wanted.count else { return nil }
    return (from...(text.count - wanted.count)).first { at in
        text[at] == wanted[0] && text[at..<(at + wanted.count)].elementsEqual(wanted)
    }
}

/// The code point whose bytes start at `at` in `text`, which is UTF-8 and is
/// cut where one starts, and how many bytes it is.
func scalar(_ text: [UInt8], _ at: Int) -> (value: UInt32, width: Int) {
    let lead = text[at]
    if lead < 0x80 { return (UInt32(lead), 1) }
    let width = min(widthOpened(by: lead), text.count - at)
    var value = UInt32(lead) & (0x7F >> UInt32(width))
    for next in text[(at + 1)..<(at + width)] { value = value << 6 | UInt32(next & 0x3F) }
    return (value, width)
}

/// How many bytes the code point is that `lead` opens, which is past ASCII.
private func widthOpened(by lead: UInt8) -> Int {
    if lead >= 0xF0 { return 4 }
    return lead >= 0xE0 ? 3 : 2
}

/// Every code point of `text`, each with the byte it starts at.
func scalars(_ text: [UInt8]) -> [(at: Int, value: UInt32)] {
    var found: [(at: Int, value: UInt32)] = []
    var at = 0
    while at < text.count {
        let (value, width) = scalar(text, at)
        found.append((at, value))
        at += width
    }
    return found
}

/// Whether `value` is in one of `ranges`, each a first and a last code point,
/// in their order.
func holds(_ ranges: [UInt32], _ value: UInt32) -> Bool {
    var low = 0
    var high = ranges.count / 2
    while low < high {
        let middle = (low + high) / 2
        if value > ranges[middle * 2 + 1] {
            low = middle + 1
        } else if value < ranges[middle * 2] {
            high = middle
        } else {
            return true
        }
    }
    return false
}

/// White space as Unicode's White_Space says.
func isWhite(_ value: UInt32) -> Bool { holds(whiteSpace, value) }

/// Alphabetic as Unicode's derived property says.
func isAlphabetic(_ value: UInt32) -> Bool { holds(alphabetic, value) }

/// Lowercase as Unicode's derived property says.
func isLowercase(_ value: UInt32) -> Bool { holds(lowercase, value) }

/// Alphabetic, or a number of any kind: `Nd`, `Nl` or `No`.
func isAlphanumeric(_ value: UInt32) -> Bool { isAlphabetic(value) || holds(numeric, value) }

func isDigit(_ byte: UInt8) -> Bool { byte >= UInt8(ascii: "0") && byte <= UInt8(ascii: "9") }

func isASCIIAlphanumeric(_ byte: UInt8) -> Bool {
    let small = byte | 0x20
    return isDigit(byte) || small >= UInt8(ascii: "a") && small <= UInt8(ascii: "z")
}

/// `text` with its ASCII letters raised, and every other byte as it is.
func raised(_ text: [UInt8]) -> [UInt8] {
    text.map { $0 >= UInt8(ascii: "a") && $0 <= UInt8(ascii: "z") ? $0 - 0x20 : $0 }
}

/// The words of `text`, between runs of white space.
func words(_ text: [UInt8]) -> [[UInt8]] {
    var found: [[UInt8]] = []
    var start: Int?
    for (at, value) in scalars(text) {
        if isWhite(value) {
            if let from = start { found.append(Array(text[from..<at])) }
            start = nil
        } else if start == nil {
            start = at
        }
    }
    if let from = start { found.append(Array(text[from...])) }
    return found
}

/// `text` without the white space at either end.
func trimmed(_ text: [UInt8]) -> [UInt8] {
    let read = scalars(text)
    guard let first = read.firstIndex(where: { !isWhite($0.value) }),
        let last = read.lastIndex(where: { !isWhite($0.value) })
    else { return [] }
    let end = last + 1 < read.count ? read[last + 1].at : text.count
    return Array(text[read[first].at..<end])
}

/// The first `most` code points of `text`.
func prefix(_ text: [UInt8], _ most: Int) -> [UInt8] {
    var at = 0
    var count = 0
    while at < text.count, count < most {
        at += scalar(text, at).width
        count += 1
    }
    return Array(text[..<at])
}

/// `text` before and after the first `separator` in it, `nil` where it has
/// none.
func cut(_ text: [UInt8], _ separator: String) -> (before: [UInt8], after: [UInt8])? {
    let wanted = Array(separator.utf8)
    guard let at = find(wanted, in: text) else { return nil }
    return (Array(text[..<at]), Array(text[(at + wanted.count)...]))
}

/// The lines of `text` as Rust reads them: cut at each line feed, without a
/// carriage return before it, and with no line after a last line feed.
func lines(_ text: [UInt8]) -> [[UInt8]] {
    var found = text.split(separator: 0x0A, omittingEmptySubsequences: false).map { Array($0) }
    let last = found.removeLast()
    found = found.map { $0.last == 0x0D ? Array($0.dropLast()) : $0 }
    return last.isEmpty ? found : found + [last]
}
