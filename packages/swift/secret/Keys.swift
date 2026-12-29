// What tells a key from a name where it stands in a path, by its letters
// alone. A key is drawn at random, and a name is written by somebody: a title,
// a slug, a date and a version are made of words and numbers, parted by what
// parts words. So a text is read piece by piece, and what is a word or a
// number says nothing of a key.

/// What the rule goes by, as the crate's tables name it.
enum KeyPieces {
    /// The most characters of a piece that says nothing of what it stands in:
    /// `Q4` and `v2` are in titles, and a key is cut as short. The words of a
    /// name are as long on the average at the least.
    static let short = 3
    /// The most digits of a number that ends words written together, as in
    /// `getUserById2`.
    static let mostNumber = 4
    /// The length of a commit's hash.
    static let commit = 40
    /// What parts the pieces of a name or of a key.
    static let joints = "_:.=+-"
}

private let joints = Array(KeyPieces.joints.utf8)

func isCapital(_ byte: UInt8) -> Bool { byte >= UInt8(ascii: "A") && byte <= UInt8(ascii: "Z") }

func isSmall(_ byte: UInt8) -> Bool { byte >= UInt8(ascii: "a") && byte <= UInt8(ascii: "z") }

/// What follows the opening of a vendor's key: the characters beside letters
/// and digits it may hold, and how many characters it has at the least.
struct KeyBody {
    let joints: String
    let least: Int

    init(_ joints: String, _ least: Int) {
        self.joints = joints
        self.least = least
    }
}

/// What the keys of a vendor open with, and what follows: that makes a key of
/// it, though it reads as words. Fewer characters are the rest of a name, as
/// in `hf_transfer`. The crate says where each is from.
let keyPrefixes: [String: KeyBody] = [
    "AIza": KeyBody("_-", 30), "AKIA": KeyBody("", 16), "ASIA": KeyBody("", 16), "ATATT": KeyBody("_=-", 41),
    "ATBB": KeyBody("", 24), "GOCSPX-": KeyBody("_-", 10), "SG.": KeyBody("._-", 61), "cfat_": KeyBody("_-", 40),
    "cfk_": KeyBody("_-", 40), "cfoat_": KeyBody("._-", 20), "cfut_": KeyBody("_-", 40), "doo_v1_": KeyBody("", 64),
    "dop_v1_": KeyBody("", 64), "dor_v1_": KeyBody("", 64), "gho_": KeyBody("", 20), "ghp_": KeyBody("", 20),
    "ghr_": KeyBody("", 20), "ghs_": KeyBody("", 20), "ghu_": KeyBody("", 20), "github_pat_": KeyBody("_", 20),
    "glagent-": KeyBody("._-", 20), "glcbt-": KeyBody("._-", 20), "gldt-": KeyBody("._-", 20),
    "glft-": KeyBody("._-", 20), "glimt-": KeyBody("._-", 20), "gloas-": KeyBody("._-", 20),
    "glpat-": KeyBody("._-", 20), "glptt-": KeyBody("._-", 20), "glrt-": KeyBody("._-", 20),
    "glsoat-": KeyBody("._-", 20), "hf_": KeyBody("", 34), "lin_api_": KeyBody("", 40), "lin_oauth_": KeyBody("", 40),
    "mat_": KeyBody("_", 20), "mcr_": KeyBody("_", 20), "mct_": KeyBody("_", 20), "npm_": KeyBody("", 36),
    "pypi-AgEI": KeyBody("_-", 61), "rk_live_": KeyBody("", 10), "rk_test_": KeyBody("", 10), "shpat_": KeyBody("", 32),
    "shpca_": KeyBody("", 32), "shppa_": KeyBody("", 32), "shprt_": KeyBody("", 32), "shpss_": KeyBody("", 32),
    "sk-": KeyBody("", 32), "sk-admin-": KeyBody("_-", 20), "sk-ant-": KeyBody("_-", 20), "sk-proj-": KeyBody("_-", 20),
    "sk-svcacct-": KeyBody("_-", 20), "sk_live_": KeyBody("", 10), "sk_test_": KeyBody("", 10),
    "syt_": KeyBody("_", 20), "whsec_": KeyBody("+=", 10), "xapp-": KeyBody("-", 10), "xoxa-": KeyBody("-", 10),
    "xoxb-": KeyBody("-", 10), "xoxc-": KeyBody("-", 10), "xoxd-": KeyBody("-", 10), "xoxe-": KeyBody("-", 10),
    "xoxo-": KeyBody("-", 10), "xoxp-": KeyBody("-", 10), "xoxr-": KeyBody("-", 10), "xoxs-": KeyBody("-", 10),
    "ya29.": KeyBody("._-", 10),
]

/// Those of ``keyPrefixes`` after which a key says its kind and version,
/// `api03-`, before what is counted. Without them, `sk-ant-` opens a slug.
let kindedPrefixes = ["sk-ant-"]

/// What a vendor's keys open with, and what is counted behind it.
private struct Opening {
    let bytes: [UInt8]
    let joints: [UInt8]
    let least: Int
    let isKinded: Bool

    /// Whether `text` opens with it, and is as long as a key.
    func opens(_ text: ArraySlice<UInt8>) -> Bool {
        guard text.starts(with: bytes) else { return false }
        var rest = text.dropFirst(bytes.count)
        if isKinded {
            guard let body = afterItsKind(rest) else { return false }
            rest = body
        }
        let held = rest.prefix(least)
        return held.count == least && held.allSatisfy { isASCIIAlphanumeric($0) || joints.contains($0) }
    }
}

private let openings = keyPrefixes.map { prefix, body in
    Opening(
        bytes: Array(prefix.utf8), joints: Array(body.joints.utf8), least: body.least,
        isKinded: kindedPrefixes.contains(prefix))
}

/// Whether a word of `text` opens with what a vendor's keys open with, and is
/// as long as one.
private func isPrefixed(_ text: [UInt8]) -> Bool {
    text.indices.contains { at in
        guard at == 0 || !isASCIIAlphanumeric(text[at - 1]) else { return false }
        return openings.contains { $0.opens(text[at...]) }
    }
}

/// What follows a key's kind and version, two to eight small letters, two
/// digits and a `-`.
private func afterItsKind(_ text: ArraySlice<UInt8>) -> ArraySlice<UInt8>? {
    let kind = text.prefix { isSmall($0) }
    let version = text.dropFirst(kind.count).prefix(3)
    guard (2...8).contains(kind.count), version.count == 3, version.prefix(2).allSatisfy(isDigit),
        version.last == UInt8(ascii: "-")
    else { return nil }
    return text.dropFirst(kind.count + 3)
}

/// `text` with a space for each percent-encoded byte past ASCII: it is a part
/// of a letter, as in `Universit%C3%A9`, and its digits are none of the
/// text's.
private func withoutLetterEscapes(_ text: [UInt8]) -> [UInt8] {
    var read: [UInt8] = []
    var at = 0
    while at < text.count {
        let isEscape =
            text[at] == UInt8(ascii: "%") && at + 2 < text.count
            && raised([text[at + 1]])[0] >= UInt8(ascii: "8") && isHex(text[at + 1]) && isHex(text[at + 2])
        read.append(isEscape ? 0x20 : text[at])
        at += isEscape ? 3 : 1
    }
    return read
}

func isHex(_ byte: UInt8) -> Bool {
    isDigit(byte) || (byte | 0x20) >= UInt8(ascii: "a") && (byte | 0x20) <= UInt8(ascii: "f")
}

/// Whether `text` reads as a key rather than as a name: it opens a word with
/// what a vendor's keys open with, or a run of ASCII letters and digits in it,
/// with the joints between them, is drawn at random, or all its runs together
/// are. Another character, a `!` or an `é`, percent-encoded or not, ends a
/// run, and hides none.
///
/// `afterACommitWord` is whether forty hexadecimal digits in it are a commit's
/// hash.
func readsAsKey(_ text: [UInt8], afterACommitWord: Bool = false) -> Bool {
    let parted = withoutLetterEscapes(text)
    if isPrefixed(parted) { return true }
    let runs = parted.split { !isASCIIAlphanumeric($0) && !joints.contains($0) }.map { Array($0) }
    let together = Array(runs.joined(separator: Array("_".utf8)))
    return (runs + [together]).contains { isDrawn($0, afterACommitWord) }
}

/// Whether `run` is long, and holds a piece that is long on its own and mixes
/// letters with digits or capitals with small letters, or a capital, a small
/// letter and a digit in what is no word. A digest after the name of its hash,
/// `sha256:…`, is a name.
private func isDrawn(_ run: [UInt8], _ afterACommitWord: Bool) -> Bool {
    guard run.count >= Withholder.keyLength else { return false }
    let pieces = run.split(omittingEmptySubsequences: false, whereSeparator: { joints.contains($0) }).map { Array($0) }
    let named = pieces.indices.filter { at in
        let isCommit = afterACommitWord && pieces[at].count == KeyPieces.commit
        let isHashed = isCommit || at > 0 && namesAHash(pieces[at - 1])
        return !isHashed || !pieces[at].allSatisfy { isDigit($0) || isHex($0) && isSmall($0) }
    }.map { pieces[$0] }
    let drawn = named.filter { !isWords($0) }
    if drawn.contains(where: { $0.count >= Withholder.keyLength }) { return true }
    let held = Array(drawn.joined())
    let isMixed = held.contains(where: isDigit) && held.contains(where: isCapital) && held.contains(where: isSmall)
    let isWorded = named.contains { isWords($0) && $0.count > KeyPieces.short }
    return isMixed && (!isWorded || drawn.contains { $0.count > KeyPieces.short })
}

/// Whether `text` is, whole, written as a commit's hash is, in small
/// hexadecimal digits.
func isACommit(_ text: [UInt8]) -> Bool {
    text.count == KeyPieces.commit && text.allSatisfy { isDigit($0) || isHex($0) && isSmall($0) }
}

/// Whether `piece` is the name of a hash, `sha256` or `md5`.
private func namesAHash(_ piece: [UInt8]) -> Bool {
    let name = raised(piece)
    let version = name.dropFirst(3)
    return name == Array("MD5".utf8)
        || name.starts(with: Array("SHA".utf8)) && !version.isEmpty && version.allSatisfy(isDigit)
}

/// Whether `piece` is a number, a word in one case or with a capital first, or
/// words written together, `getUserById2`: those are three letters long on
/// the average at the least, and what is drawn at random changes case sooner.
private func isWords(_ piece: [UInt8]) -> Bool {
    let letters = Array(piece[..<(piece.lastIndex { !isDigit($0) }.map { $0 + 1 } ?? 0)])
    if letters.isEmpty { return true }
    if letters.contains(where: isDigit) { return false }
    let words = segmentWords(letters).count
    let digits = piece.count - letters.count
    let isJoined =
        letters.contains(where: isCapital) && letters.contains(where: isSmall)
        && letters.count >= KeyPieces.short * words
    return isJoined && digits <= KeyPieces.mostNumber || digits == 0 && words == 1
}
