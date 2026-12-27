// Where an address carries a credential.

/// What stands between an address's scheme and the rest of it.
let scheme = Array("://".utf8)

/// Whether a byte opens an address's query or its fragment.
private func endsPath(_ byte: UInt8) -> Bool { byte == UInt8(ascii: "?") || byte == UInt8(ascii: "#") }

/// How many of the bytes a scheme is written in `text` opens with, where it
/// opens with a letter.
private func schemeEnds(_ text: [UInt8]) -> Int {
    guard let first = text.first, isCapital(first) || isSmall(first) else { return 0 }
    return text.firstIndex { !isASCIIAlphanumeric($0) && !Array("+-.".utf8).contains($0) } ?? text.count
}

/// Whether `url` opens with a scheme and its `://`, as a whole URL does.
func hasScheme(_ url: [UInt8]) -> Bool {
    let ends = schemeEnds(url)
    return ends > 0 && url[ends...].starts(with: scheme)
}

/// `value` with its path, and the query and the fragment after it, as `shown`
/// answers them, where it is an address with a path.
func withinPath(_ value: [UInt8], _ shown: ([UInt8]) -> [UInt8]) -> [UInt8] {
    // A `/` in a query or a fragment opens no path.
    guard let (before, rest) = cut(value, "://"), let (authority, path) = cut(rest, "/"),
        !authority.contains(where: endsPath)
    else { return value }
    var written = before + scheme
    written += authority
    written.append(UInt8(ascii: "/"))
    written += shown(path)
    return written
}

/// `path` with each of its segments as `shown` answers it, and its query and
/// its fragment as they are.
func eachSegment(_ path: [UInt8], _ shown: ([UInt8]) -> [UInt8]) -> [UInt8] {
    let ends = path.firstIndex(where: endsPath) ?? path.count
    let segments = path[..<ends].split(separator: UInt8(ascii: "/"), omittingEmptySubsequences: false)
    return Array(segments.map { shown(Array($0)) }.joined(separator: [UInt8(ascii: "/")])) + path[ends...]
}

// MARK: A segment's parameters

/// What opens the parameters `text` starts with: a `;`, or a `;`, `?` or `#`
/// that is percent-encoded. Nothing where it starts with none.
private func opener(_ text: ArraySlice<UInt8>) -> [UInt8] {
    if text.first == UInt8(ascii: ";") { return [UInt8(ascii: ";")] }
    let start = Array(text.prefix(3))
    return ["%3B", "%3F", "%23"].contains { raised(start) == Array($0.utf8) } ? start : []
}

/// A path segment's name, what opens the parameters it is given, and those:
/// from the first opener, where a `=` stands somewhere after it, or where a
/// key stands after a `#`. Without them the name is the whole segment.
func nameAndGiven(_ segment: [UInt8]) -> (name: [UInt8], opener: [UInt8], given: [UInt8]) {
    guard let at = segment.indices.first(where: { !opener(segment[$0...]).isEmpty }) else { return (segment, [], []) }
    let opens = opener(segment[at...])
    let given = Array(segment[(at + opens.count)...])
    let isGiven =
        given.contains(UInt8(ascii: "=")) || find(Array("%3D".utf8), in: raised(given)) != nil
        || opens == Array("%23".utf8) && readsAsKey(standing(given))
    return isGiven ? (Array(segment[..<at]), opens, given) : (segment, [], [])
}

// MARK: A login

/// Where the login ends in `rest`, what follows an address's `://`: as it is
/// written first, since a `/` that is percent-encoded is a part of a login,
/// and then as it is read, where its `@` is percent-encoded.
private func loginWritten(_ rest: [UInt8]) -> Int? {
    var written = Logins(rest)
    if let ends = written.ends(from: 0) { return ends }
    var read = Logins(standing(rest))
    guard let ends = read.ends(from: 0) else { return nil }
    let at = writtenAt(rest, ends)
    return isGiven(Array(rest[..<written.path(from: at)]), at) ? nil : at
}

/// Whether `at` is within the parameters of the last segment of `address`,
/// which are withheld as such: a percent-encoded `@` there closes no login.
func isGiven(_ address: [UInt8], _ at: Int) -> Bool {
    let starts = address[..<at].lastIndex(of: UInt8(ascii: "/")).map { $0 + 1 } ?? 0
    return at >= starts + nameAndGiven(Array(address[starts...])).name.count
}

/// Where the login of a URL written without its scheme ends, at its `@`.
///
/// A text that opens with a `/` is a path, whose `@` is its own, and so is an
/// `@` past the first `/`, as in `packages/@scope/name`. A version after it
/// makes a package of what stands in front, `name@1.2.3`, unless that holds a
/// `:`.
func loginWithoutScheme(_ url: [UInt8]) -> Int? {
    var at = loginWritten(url)
    if at == nil {
        // A scheme with a slash too few, `https:/<login>@host`, is cut where
        // the text as it stands holds no login.
        let cut = slashesEnd(url)
        let rest = Array(url[cut...])
        at = loginWritten(rest).map { cut + $0 }
    }
    guard let at else { return nil }
    let login = standing(Array(url[..<at]))
    if login.isEmpty || login.first == UInt8(ascii: "/") { return nil }
    let host = standing(Array(url[at...])).dropFirst().prefix { !endsAuthority($0) }
    return isVersion(Array(host)) && !login.contains(UInt8(ascii: ":")) ? nil : at
}

/// Where a scheme, its `:` and the slashes after it end that `url` opens
/// with: at its start where it does not open so.
private func slashesEnd(_ url: [UInt8]) -> Int {
    let ends = schemeEnds(url)
    guard ends > 0, ends < url.count, url[ends] == UInt8(ascii: ":") else { return 0 }
    let rest = url[(ends + 1)...]
    let past = rest.firstIndex { $0 != UInt8(ascii: "/") && $0 != UInt8(ascii: "\\") } ?? url.count
    return past == ends + 1 ? 0 : past
}

/// Whether `host` is a version, `1.2.3-rc.1` or `v2`, and no address of a
/// machine.
private func isVersion(_ host: [UInt8]) -> Bool {
    let isMarked = host.first == UInt8(ascii: "v")
    let labels = host.dropFirst(isMarked ? 1 : 0).split(separator: UInt8(ascii: "."), omittingEmptySubsequences: false)
    let isNumber = { (label: ArraySlice<UInt8>) in !label.isEmpty && label.allSatisfy(isDigit) }
    let isLabel = { (label: ArraySlice<UInt8>) in
        !label.isEmpty
            && label.allSatisfy { isASCIIAlphanumeric($0) || $0 == UInt8(ascii: "+") || $0 == UInt8(ascii: "-") }
    }
    return labels.first.map(isNumber) == true && labels.dropFirst().allSatisfy(isLabel)
        && (isMarked || labels.count != 4 || !labels.allSatisfy(isNumber))
}
