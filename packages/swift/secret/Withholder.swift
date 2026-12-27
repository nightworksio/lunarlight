import Lunarlight

// Keeping a credential out of anything an operator is shown.
//
// A service that fails while authenticating says so with the credential in
// hand, and that sentence becomes an error's detail and a notification. So
// the withholding happens at the one place every such sentence passes
// through, rather than at each place that makes one.
//
// Two shapes arrive here, told apart by shape. A settings line is a name, a
// separator and a value, and its name is one word with a value after it. A
// sentence has a colon in it because English does, and reading the front of
// a sentence as a name is how a diagnosis loses its diagnosis. So where there
// is a name to read, the name decides and withholding is the default; where
// there is none, only the narrow rules that read as configuration wherever
// they appear fire.

/// The rules that take a credential out of another service's words, showing
/// a marker in place of a value.
///
/// What a caller chooses is the marker, never the splitting: one line cannot
/// be read as a setting in one place and as a sentence in another.
public struct Withholder: Sendable, Hashable {
    /// The shortest run that reads as a key where it stands as a path segment
    /// of its own.
    public static let keyLength = 20

    /// A JWT, as a pattern every language's reader reads alike: what may
    /// stand before it, then the token itself as the first group.
    public static let jwt =
        #"(?:^|[^A-Za-z0-9_-]|\\[nrt]|%[0-9A-Fa-f]{2})"#
        + #"(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+"#
        + #"|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))"#

    /// The rules, showing `[REDACTED]`.
    public static let standard = Withholder(unchecked: Secret.redacted)

    /// What is shown in place of a value.
    public let marker: String

    private let mark: [UInt8]

    private init(unchecked marker: String) {
        self.marker = marker
        self.mark = Array(marker.utf8)
    }

    /// The rules, showing `marker` in place of a value; `nil` where the
    /// marker is blank, as a value replaced by nothing reads as one that was
    /// never there.
    public init?(marker: String) {
        guard !trimmed(Array(marker.utf8)).isEmpty else { return nil }
        self.init(unchecked: marker)
    }

    /// One line of prose as it is safe to show.
    public func withheld(_ line: String) -> String { text(withheld(Array(line.utf8))) }

    /// One line as it is safe to show: a setting whose name `vouched` does
    /// not take keeps its name and loses its value.
    public func withheld(_ line: String, vouchedFor vouched: (String) -> Bool) -> String {
        text(withheld(Array(line.utf8)) { vouched(text($0)) })
    }

    /// Every line of `text`, each withheld where it carries a credential.
    public func withheld(everyLineOf text: String) -> String { self.text(everyLine(Array(text.utf8))) }

    /// At most `most` characters of `said`, each a code point, withheld
    /// before it is cut, so that a credential the cut goes through is
    /// withheld whole.
    ///
    /// Four times as many characters, and 1024 at the least, are withheld
    /// before the cut, and the cut is withheld again, which may make the
    /// excerpt longer.
    public func excerpt(_ said: String, most: Int) -> String {
        let most = max(most, 0)
        let given = Array(said.utf8)
        let read = most <= Int.max / 4 ? prefix(given, max(4 * most, 1024)) : given
        return text(everyLine(prefix(everyLine(read), most)))
    }

    /// `value` with anything after its question mark withheld: which
    /// parameter holds a key cannot be told.
    public func withoutQuery(_ value: String) -> String { text(withoutQuery(Array(value.utf8))) }

    /// `value` with every place a URL can carry a credential in withheld: the
    /// query, a fragment of parameters, the login in front of each host, and
    /// a path segment that is a key.
    public func withoutCredentials(_ value: String) -> String {
        text(withoutFragment(withoutQuery(addressed(Array(value.utf8)))))
    }

    private func text(_ bytes: [UInt8]) -> String { String(decoding: bytes, as: UTF8.self) }

    // MARK: A line

    private func everyLine(_ text: [UInt8]) -> [UInt8] {
        Array(lines(text).map { withheld($0) }.joined(separator: [0x0A]))
    }

    private func withheld(_ line: [UInt8]) -> [UInt8] { withheld(line) { !isSecret($0) } }

    /// The separator is whichever of `:` and `=` comes first, because either
    /// can appear inside the other's value. What stands before it is a name
    /// only where it is one and what follows is a value rather than a clause;
    /// a sentence is read for the credentials inside it instead.
    private func withheld(_ given: [UInt8], _ vouched: ([UInt8]) -> Bool) -> [UInt8] {
        // A JWT is known by its shape wherever it stands, before the line is
        // read for a name: no list vouches for one.
        let line = withoutTokens(given)
        guard let at = line.firstIndex(where: { $0 == UInt8(ascii: ":") || $0 == UInt8(ascii: "=") }) else {
            return line
        }
        let value = Array(line[(at + 1)...])
        // A name with nothing after it opens a block, and a value an earlier
        // pass withheld has nothing left to take.
        if trimmed(value).isEmpty || alreadyWithheld(value) { return line }
        let named = trimmed(Array(line[..<at]))
        var shown = Array(line[...at])
        shown.append(0x20)
        shown += mark
        if hidesTheLine(named) { return shown }
        let reads = readsAsName(named) && (namesAField(named) || words(value).count == 1)
        return reads && !vouched(named) ? shown : withheldWithin(line)
    }

    /// Whether what stands after a separator is the front of the marker, left
    /// by an earlier pass.
    private func alreadyWithheld(_ value: [UInt8]) -> Bool { mark.starts(with: trimmed(value)) }

    /// A line of prose, with any credential in it withheld. A line that
    /// needed nothing is answered as it came, and one that did is rebuilt
    /// from its words.
    private func withheldWithin(_ line: [UInt8]) -> [UInt8] {
        var safe: [[UInt8]] = []
        var takesNext = false
        for word in words(line) {
            if takesNext {
                takesNext = false
                safe.append(alreadyWithheld(word) ? word : mark)
                continue
            }
            let header = word.last == UInt8(ascii: ":") ? Array(word.dropLast()) : nil
            if let header, hidesTheLine(header) {
                safe += [word, mark]
                break
            }
            let shown = withheldWord(word)
            safe.append(shown)
            // `api_key: abc123`, where what stands in front of the colon is a
            // field's name and not a sentence's word.
            if let header, shown == word { takesNext = isSecret(header) && namesAField(header) }
        }
        let rebuilt = Array(safe.joined(separator: [0x20]))
        return find(mark, in: rebuilt) == nil ? line : rebuilt
    }

    /// One word of prose with the rules for one word applied in turn, each to
    /// what the one before it left.
    private func withheldWord(_ word: [UInt8]) -> [UInt8] {
        let held = addressed(word)
        let shown = paired(joined(held) ?? held)
        let queried = cut(shown, "?").map { $0.after.contains(UInt8(ascii: "=")) } ?? false
        return withoutFragment(queried ? withoutQuery(shown) : shown)
    }

    /// One word that is a whole setting, `api_key=abc123` or
    /// `api_key:abc123`, withheld, from the first of the first `:` and the
    /// first `=` whose name is secret.
    private func joined(_ word: [UInt8]) -> [UInt8]? {
        let separators = [UInt8(ascii: ":"), UInt8(ascii: "=")].compactMap { word.firstIndex(of: $0) }.sorted()
        guard let at = separators.first(where: { isSecret(Array(word[..<$0])) }) else { return nil }
        let value = Array(word[(at + 1)...])
        return value.isEmpty || alreadyWithheld(value) ? nil : Array(word[...at]) + mark
    }

    /// A word of pairs, `a=1&token=<token>`, with the value of every pair
    /// whose name is secret withheld.
    private func paired(_ word: [UInt8]) -> [UInt8] {
        var shown: [UInt8] = []
        var pair: [UInt8] = []
        for byte in word {
            if byte == UInt8(ascii: "&") || byte == UInt8(ascii: ";") {
                shown += joined(pair) ?? pair
                shown.append(byte)
                pair = []
            } else {
                pair.append(byte)
            }
        }
        shown += joined(pair) ?? pair
        return shown
    }

    // MARK: An address

    private func withoutQuery(_ value: [UInt8]) -> [UInt8] {
        guard let (address, _) = cut(value, "?") else { return value }
        return address + Array("?".utf8) + mark
    }

    /// Only in an address, and only where the fragment holds a parameter,
    /// since `#top` is a place on a page.
    private func withoutFragment(_ value: [UInt8]) -> [UInt8] {
        guard let (address, fragment) = cut(value, "#"), find(scheme, in: address) != nil,
            fragment.contains(UInt8(ascii: "="))
        else { return value }
        return address + Array("#".utf8) + mark
    }

    /// The value with its logins and the keys of its paths withheld.
    private func addressed(_ value: [UInt8]) -> [UInt8] { withoutPathKeys(withoutLogins(value)) }

    /// The value with the login in front of every host in it withheld,
    /// whole: a token can be the name.
    private func withoutLogins(_ value: [UInt8]) -> [UInt8] {
        var shown: [UInt8] = []
        var rest = value
        while let (before, after) = cut(rest, "://") {
            shown += before
            shown += scheme
            if let at = loginEnds(after) {
                shown += mark
                rest = Array(after[at...])
            } else {
                rest = after
            }
        }
        shown += rest
        return shown
    }

    /// The value with every path segment that is a key withheld: one after a
    /// segment that names a credential, and one long and dense enough to
    /// read as a key on its own.
    private func withoutPathKeys(_ value: [UInt8]) -> [UInt8] {
        guard let (before, rest) = cut(value, "://") else { return value }
        let ends = rest.firstIndex { $0 == UInt8(ascii: "?") || $0 == UInt8(ascii: "#") } ?? rest.count
        guard let (authority, path) = cut(Array(rest[..<ends]), "/") else { return value }
        var afterAName = false
        let segments = path.split(separator: UInt8(ascii: "/"), omittingEmptySubsequences: false).map {
            slice -> [UInt8] in
            let segment = Array(slice)
            let named = namesAKey(segment)
            let keyed = afterAName && !named || readsAsKey(segment)
            afterAName = named
            return keyed && !segment.isEmpty && !alreadyWithheld(segment) ? mark : segment
        }
        var shown = before
        shown += scheme
        shown += authority
        for segment in segments {
            shown.append(UInt8(ascii: "/"))
            shown += segment
        }
        shown += rest[ends...]
        return shown
    }

    /// `text` with each JWT in it as the marker.
    func withoutTokens(_ text: [UInt8]) -> [UInt8] {
        var shown: [UInt8] = []
        var at = 0
        while let found = tokenIn(text, from: at) {
            shown += text[at..<found.lowerBound]
            shown += mark
            at = found.upperBound
        }
        shown += text[at...]
        return shown
    }
}

/// What stands between an address's scheme and the rest of it.
private let scheme = Array("://".utf8)

/// Whether a path segment reads as a key: long, of ASCII letters and digits
/// alone, and holding both.
private func readsAsKey(_ segment: [UInt8]) -> Bool {
    segment.count >= Withholder.keyLength && segment.allSatisfy(isASCIIAlphanumeric)
        && segment.contains(where: isDigit) && !segment.allSatisfy(isDigit)
}

private func endsAuthority(_ byte: UInt8) -> Bool {
    byte == UInt8(ascii: "/") || byte == UInt8(ascii: "?") || byte == UInt8(ascii: "#")
}

/// Where the login ends in what follows an address's `://`: at the `@` that
/// closes it, or nothing where the address carries none.
///
/// Where the authority holds no `@`, an authority of `<name>:<password>`
/// followed in the same word by an `@` is a password cut short by a `/`, `?`
/// or `#` it should have encoded, and the login runs to the last `@` in front
/// of the host. An authority without a colon is a host, one whose colon is
/// followed only by digits is a host and its port, and one that opens on `[`
/// is an IPv6 address.
private func loginEnds(_ rest: [UInt8]) -> Int? {
    let sign = UInt8(ascii: "@")
    let ends = rest.firstIndex(where: endsAuthority) ?? rest.count
    let authority = Array(rest[..<ends])
    if let closes = authority.lastIndex(of: sign) { return closes }
    guard let (_, password) = cut(authority, ":"), authority.first != UInt8(ascii: "["),
        !password.allSatisfy(isDigit), let at = rest[ends...].firstIndex(of: sign)
    else { return nil }
    // The `@` has to stand in the same word and in front of any other
    // address.
    let between = Array(rest[ends..<at])
    if scalars(between).contains(where: { isWhite($0.value) }) || find(scheme, in: between) != nil { return nil }
    // From there the host is read as an authority is, within the word.
    let after = Array(rest[(at + 1)...])
    let host = scalars(after).first { $0.value < 0x80 && endsAuthority(UInt8($0.value)) || isWhite($0.value) }
    return after[..<(host?.at ?? after.count)].lastIndex(of: sign).map { at + 1 + $0 } ?? at
}

// MARK: A token

/// How every token's header, and a signed token's payload, opens.
private let opening = Array("eyJ".utf8)

/// The fewest characters a token's header is written in.
private let shortestHeader = 14

/// Where the run of characters base64url writes from `at` ends.
private func run(_ text: [UInt8], _ at: Int) -> Int {
    text[at...].firstIndex {
        !isASCIIAlphanumeric($0) && $0 != UInt8(ascii: "-") && $0 != UInt8(ascii: "_")
    } ?? text.count
}

private func isDot(_ text: [UInt8], _ at: Int) -> Bool { at < text.count && text[at] == UInt8(ascii: ".") }

private func isHex(_ byte: UInt8) -> Bool {
    isDigit(byte) || (byte | 0x20) >= UInt8(ascii: "a") && (byte | 0x20) <= UInt8(ascii: "f")
}

/// Whether a token may begin at `at`: at the start, after a character
/// base64url does not write, or after an escape whose last characters are its
/// own.
private func begins(_ text: [UInt8], _ at: Int) -> Bool {
    guard at > 0, run(text, at - 1) >= at else { return true }
    let last = text[at - 1]
    let escaped = at >= 2 && text[at - 2] == UInt8(ascii: "\\") && Array("nrt".utf8).contains(last)
    let encoded = at >= 3 && text[at - 3] == UInt8(ascii: "%") && isHex(text[at - 2]) && isHex(last)
    return escaped || encoded
}

/// Where the first JWT in `text` from `from` on is: a header, and then the
/// four parts of an encrypted token or the payload and signature of a signed
/// one.
private func tokenIn(_ text: [UInt8], from: Int) -> Range<Int>? {
    var from = from
    while let at = find(opening, in: text, from: from) {
        if begins(text, at) {
            let header = run(text, at)
            if header - at >= shortestHeader, isDot(text, header),
                let end = encrypted(text, header + 1) ?? signed(text, header + 1)
            {
                return at..<end
            }
        }
        from = at + 1
    }
    return nil
}

/// Where an encrypted token's tag ends, from its encrypted key at `at`, empty
/// or not, then three parts that are not empty.
private func encrypted(_ text: [UInt8], _ at: Int) -> Int? {
    var end = run(text, at)
    for _ in 0..<3 {
        guard isDot(text, end) else { return nil }
        let part = run(text, end + 1)
        guard part > end + 1 else { return nil }
        end = part
    }
    return end
}

/// Where a signed token's signature ends, from a payload at `at` that starts
/// `eyJ`, a dot and a signature, empty or not.
private func signed(_ text: [UInt8], _ at: Int) -> Int? {
    guard text[at...].starts(with: opening) else { return nil }
    let end = run(text, at)
    return isDot(text, end) ? run(text, end + 1) : nil
}

/// An address that carries a login in front of its host, such as
/// `postgres://app:hunter2@db/app`, shown with its login withheld,
/// `postgres://[REDACTED]@db/app`.
public struct Login: Sendable, Equatable, Redacting {
    /// What stands before `://`.
    public let scheme: String
    /// The login, up to its closing `@`.
    public let login: Secret
    /// The rest of the address, from that `@` on.
    public let rest: String

    /// The login in front of the host of `address`, `nil` where it carries
    /// none. It is read out of the authority alone, so an `@` in a path or a
    /// query is not mistaken for one, and at the last `@` in it, which is the
    /// one every client splits on.
    public init?(in address: String) {
        guard let (before, after) = cut(Array(address.utf8), "://"), let at = loginEnds(after) else { return nil }
        self.scheme = String(decoding: before, as: UTF8.self)
        self.login = Secret(String(decoding: after[..<at], as: UTF8.self))
        self.rest = String(decoding: after[at...], as: UTF8.self)
    }

    public var description: String { "\(scheme)://\(login)\(rest)" }
}
