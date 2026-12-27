// The logins of a text of many addresses, read once. What follows an address's
// `://` is looked through for the end of its host, a `:`, an `@` and white
// space, each of which may stand far behind it. A text is a stranger's, so
// where each stands is kept from one address to the next, and no byte is
// looked at once for every address in front of it.

/// Where in a text the next of what is looked for is, asked for places that
/// only grow.
private struct Ahead {
    private let text: [UInt8]
    private let next: ([UInt8], Int) -> Int?
    private var at = -1

    /// What `next` finds in `text` from a place on.
    init(_ text: [UInt8], _ next: @escaping ([UInt8], Int) -> Int?) {
        self.text = text
        self.next = next
    }

    /// Each byte that `isWanted` takes.
    init(_ text: [UInt8], where isWanted: @escaping (UInt8) -> Bool) {
        self.init(text) { text, start in text[start...].firstIndex(where: isWanted) }
    }

    /// Where the first from `start` on is, or the length of the text.
    mutating func first(from start: Int) -> Int {
        if at < start { at = next(text, start) ?? text.count }
        return at
    }
}

/// Where the last `@` in front of an end is, looked for once for each end.
private struct LastAt {
    private let text: [UInt8]
    private var ends = -1
    private var at: Int?

    init(_ text: [UInt8]) { self.text = text }

    /// The last `@` from `start` to `ends`.
    mutating func within(_ start: Int, _ ends: Int) -> Int? {
        if self.ends != ends {
            at = text[start..<max(start, ends)].lastIndex(of: UInt8(ascii: "@"))
            self.ends = ends
        }
        return at.flatMap { $0 < start ? nil : $0 }
    }
}

/// Whether a byte starts an address's path, query or fragment.
func endsAuthority(_ byte: UInt8) -> Bool {
    byte == UInt8(ascii: "/") || byte == UInt8(ascii: "?") || byte == UInt8(ascii: "#")
}

/// Where the first code point of `text` from `start` on is that is white
/// space, or a byte that `isWanted` takes.
private func white(_ text: [UInt8], _ start: Int, or isWanted: (UInt8) -> Bool = { _ in false }) -> Int? {
    var at = start
    while at < text.count {
        let (value, width) = scalar(text, at)
        if isWhite(value) || isWanted(text[at]) { return at }
        at += width
    }
    return nil
}

/// The logins in a text, each asked for by where an address's `://` ends, for
/// places that only grow.
///
/// Where a segment ends is asked ahead of them. After an escaped `@` that
/// closes no login, since it stands in what a segment is given, an address
/// that opens in front of it is read on from there, so it may lose more than
/// its login, and never less.
struct Logins {
    private let text: [UInt8]
    private var paths: Ahead
    private var colons: Ahead
    private var noDigits: Ahead
    private var closes: Ahead
    private var addresses: Ahead
    private var whites: Ahead
    private var hostEnds: Ahead
    private var authority: LastAt
    private var host: LastAt

    init(_ text: [UInt8]) {
        self.text = text
        paths = Ahead(text, where: endsAuthority)
        colons = Ahead(text) { $0 == UInt8(ascii: ":") }
        noDigits = Ahead(text) { !isDigit($0) }
        closes = Ahead(text) { $0 == UInt8(ascii: "@") }
        addresses = Ahead(text) { text, start in find(scheme, in: text, from: start) }
        whites = Ahead(text) { text, start in white(text, start) }
        hostEnds = Ahead(text) { text, start in white(text, start, or: endsAuthority) }
        authority = LastAt(text)
        host = LastAt(text)
    }

    /// Where the path, the query or the fragment opens, from `start` on.
    mutating func path(from start: Int) -> Int { paths.first(from: start) }

    /// Where the login ends in what follows an address's `://`, from `start`
    /// on: at the `@` that closes it, or nothing where the address carries
    /// none.
    ///
    /// Where the authority holds no `@`, an authority of `<name>:<password>`
    /// followed in the same word by an `@` is a password cut short by a `/`,
    /// `?` or `#` it should have encoded, and the login runs to the last `@`
    /// in front of the host. An authority without a colon is a host, one whose
    /// colon is followed only by digits is a host and its port, and one that
    /// opens on `[` is an IPv6 address.
    mutating func ends(from start: Int) -> Int? {
        let ends = path(from: start)
        if let closed = authority.within(start, ends) { return closed }
        let colon = colons.first(from: start)
        if colon >= ends || text[start] == UInt8(ascii: "[") || noDigits.first(from: colon + 1) >= ends { return nil }
        // The `@` has to stand in the same word and in front of any other
        // address.
        let at = closes.first(from: ends)
        if at == text.count || whites.first(from: ends) < at || addresses.first(from: ends) < at { return nil }
        // From there the host is read as an authority is, within the word.
        return host.within(at + 1, hostEnds.first(from: at + 1)) ?? at
    }

    /// Where the login ends in `rest`, what follows one address's `://`.
    static func end(_ rest: [UInt8]) -> Int? {
        var logins = Logins(rest)
        return logins.ends(from: 0)
    }
}
