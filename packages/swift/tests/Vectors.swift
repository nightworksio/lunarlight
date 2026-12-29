import Foundation
import Lunarlight
import LunarlightSecret
import XCTest

/// Why a runner could not answer a case, which is a failure of the test.
struct Unanswerable: Error, CustomStringConvertible {
    let description: String

    init(_ description: String) { self.description = description }
}

/// One vector: its case, what it asks and what it expects.
struct Vector {
    let name: String
    let input: JSON
    let expect: JSON

    /// The first part of the case's path, which says what kind it is.
    var kind: String { String(name.prefix { $0 != "/" }) }
}

/// The vectors of a component and the constants of its crate, read from the
/// repository when a test runs, as every language's runner reads them.
enum Vectors {
    /// The repository's root, from where this file is.
    static let root = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()

    /// The files that mark a directory of vectors a package here passes
    /// over: one the crate alone answers, and one the bridge, which every
    /// package here is a layer over, carries no form of.
    private static let markers = ["CRATE-ONLY.md", "PASSED-OVER-BY-BRIDGE.md"]

    static func bytes(_ path: String) throws -> [UInt8] {
        [UInt8](try Data(contentsOf: root.appendingPathComponent(path)))
    }

    /// Every file under a component's directory, by its path there.
    static func files(_ component: String) throws -> [String: [UInt8]] {
        var found: [String: [UInt8]] = [:]
        try walk("vectors/\(component)", "", &found)
        return found
    }

    private static func walk(_ directory: String, _ prefix: String, _ found: inout [String: [UInt8]]) throws {
        let at = root.appendingPathComponent(directory)
        for name in try FileManager.default.contentsOfDirectory(atPath: at.path) where !name.hasPrefix(".") {
            var isDirectory: ObjCBool = false
            let path = "\(directory)/\(name)"
            _ = FileManager.default.fileExists(
                atPath: root.appendingPathComponent(path).path, isDirectory: &isDirectory)
            if isDirectory.boolValue {
                try walk(path, "\(prefix)\(name)/", &found)
            } else {
                found[prefix + name] = try bytes(path)
            }
        }
    }

    /// Every vector of a component a package here answers, in the order of
    /// their cases, each held to say it is the case it is filed as. What it
    /// passes over is marked where the vectors are, so no test keeps a list
    /// of its own.
    ///
    /// A text that may look like a credential has a seam in it, `<>`, in the
    /// components whose README says so, which is taken out.
    static func read(_ component: String, hasSeams: Bool = false) throws -> [Vector] {
        let files = try Vectors.files(component)
        let alone = files.keys.flatMap { path in
            markers.filter { path == $0 || path.hasSuffix("/\($0)") }.map { String(path.dropLast($0.count)) }
        }
        var vectors: [Vector] = []
        for path in files.keys.sorted() where path.hasSuffix(".json") {
            if alone.contains(where: { path.hasPrefix($0) }) { continue }
            let name = String(path.dropLast(".json".count))
            var text = files[path] ?? []
            if hasSeams {
                text = Array(String(decoding: text, as: UTF8.self).replacingOccurrences(of: "<>", with: "").utf8)
            }
            let held = try JSON(reading: text)
            guard held["component"]?.asText == component, held["case"]?.asText == name, let input = held["input"],
                let expect = held["expect"]
            else { throw Unanswerable("\(component)/\(name) does not say it is that case") }
            vectors.append(Vector(name: name, input: input, expect: expect))
        }
        return vectors
    }

    /// The constants of a crate, as its `tables.json` writes them.
    static func tables(_ component: String) throws -> JSON {
        try JSON(reading: try bytes("crates/lunarlight-\(component)/tables.json"))
    }

    /// Whether two values are one, a number by its value however it is
    /// written.
    static func same(_ one: JSON, _ other: JSON) -> Bool {
        switch (one, other) {
        case (.number(let one), .number(let other)):
            if one == other { return true }
            // Two whole numbers of other digits are two numbers, even where a
            // double holds both as one.
            let (one, other) = (one.description, other.description)
            let isWhole = [one, other].allSatisfy { !$0.contains(where: { ".eE".contains($0) }) }
            return !isWhole && Double(one) == Double(other)
        case (.list(let one), .list(let other)):
            return one.count == other.count && zip(one, other).allSatisfy { same($0, $1) }
        case (.object(let ours), .object(let theirs)):
            // Of a name written twice the last counts, as every reader of a
            // vector has it.
            let names = Set(ours.map { Array($0.name.utf8) })
            return names == Set(theirs.map { Array($0.name.utf8) })
                && ours.allSatisfy { same(one.at($0.name), other.at($0.name)) }
        default: return one == other
        }
    }
}

/// Answers every one of `vectors`, and fails once, naming each that is
/// answered otherwise than it expects, or where there is none.
func answerEvery(
    _ vectors: [Vector], file: StaticString = #filePath, line: UInt = #line, _ answer: (Vector) throws -> JSON
) {
    var wrong: [String] = []
    for vector in vectors {
        do {
            tell(vector, try answer(vector), &wrong)
        } catch {
            wrong.append("\(vector.name)\n  failed: \(error)")
        }
    }
    report(vectors.count, wrong, file, line)
}

/// The same, of answers that are awaited.
func answerEvery(
    _ vectors: [Vector], file: StaticString = #filePath, line: UInt = #line,
    awaiting answer: (Vector) async throws -> JSON
) async {
    var wrong: [String] = []
    for vector in vectors {
        do {
            tell(vector, try await answer(vector), &wrong)
        } catch {
            wrong.append("\(vector.name)\n  failed: \(error)")
        }
    }
    report(vectors.count, wrong, file, line)
}

private func tell(_ vector: Vector, _ answered: JSON, _ wrong: inout [String]) {
    if Vectors.same(vector.expect, answered) { return }
    wrong.append("\(vector.name)\n<<< expected\n\(vector.expect.written)\n>>>\n<<< answered\n\(answered.written)\n>>>")
}

private func report(_ count: Int, _ wrong: [String], _ file: StaticString, _ line: UInt) {
    if count == 0 { XCTFail("no vector was read", file: file, line: line) }
    if wrong.isEmpty { return }
    let listed = wrong.joined(separator: "\n\n")
    XCTFail("\(wrong.count) of \(count) vectors are answered otherwise:\n\n\(listed)", file: file, line: line)
}

extension JSON {
    /// An answer, as a vector expects one.
    static func ok(_ answer: JSON) -> JSON { ["ok": answer] }

    /// A refusal, as a vector expects one.
    static func error(_ kind: String) -> JSON { ["error": .text(kind)] }

    /// The secret `value`, under the name and bound to the hosts this says, or
    /// under none and to nothing where it is `null`.
    func bound(_ value: String) throws -> Secret {
        guard self != JSON.null else { return Secret(value) }
        let hosts = try Bound(try strings("hosts"))
        return Secret(value, named: self["name"]?.asText)
            .bound(to: self["plain"]?.asBool == true ? hosts.overPlain() : hosts)
    }

    /// The member `name`, or `null`.
    func at(_ name: String) -> JSON { self[name] ?? JSON.null }

    /// The text under `name`, which a vector must have.
    func string(_ name: String) throws -> String {
        guard let text = self[name]?.asText else { throw Unanswerable("no text under \(name)") }
        return text
    }

    /// The texts under `name`, which a vector must have.
    func strings(_ name: String) throws -> [String] {
        guard let texts = self[name]?.asTexts else { throw Unanswerable("no texts under \(name)") }
        return texts
    }

    /// The bytes under `key`, or in base64 under `<key>_base64`.
    func body(_ key: String) throws -> [UInt8] {
        if let text = self[key]?.asText { return Array(text.utf8) }
        guard let written = self["\(key)_base64"]?.asText, let bytes = Data(base64Encoded: written) else {
            throw Unanswerable("no bytes under \(key)")
        }
        return [UInt8](bytes)
    }

    /// The headers a list of pairs writes.
    func headers() throws -> [HeaderField] {
        try (items ?? []).map { pair in
            guard let texts = pair.asTexts, texts.count == 2 else {
                throw Unanswerable("a header is a name and a value")
            }
            return HeaderField(texts[0], texts[1])
        }
    }

    /// The names of an object's members, but for `sides`: what is asked.
    func asked(beside sides: Set<String> = []) throws -> String {
        let names = (members ?? []).map(\.name).filter { !sides.contains($0) }
        guard names.count == 1 else { throw Unanswerable("\(names) asks other than one thing") }
        return names[0]
    }

    /// What `answer` gives each text of a list, by the text.
    func eachText(_ answer: (String) throws -> JSON) throws -> JSON {
        guard let texts = asTexts else { throw Unanswerable("no list of texts") }
        return .object(try texts.map { JSON.Member($0, try answer($0)) })
    }

    /// What `answer` gives each member of an object, by its name.
    func eachMember(_ answer: (String, JSON) throws -> JSON) throws -> JSON {
        guard let members else { throw Unanswerable("no object") }
        return .object(try members.map { JSON.Member($0.name, try answer($0.name, $0.value)) })
    }

    static func headers(_ headers: [HeaderField]) -> JSON { .list(headers.map { [.text($0.name), .text($0.value)] }) }
}

/// The instant a vector writes.
func moment(_ written: String) throws -> Date {
    guard let read = Instant.read(written) else { throw Unanswerable("\(written) is no instant") }
    return read
}
