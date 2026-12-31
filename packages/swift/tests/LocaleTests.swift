import Foundation
import Lunarlight
import LunarlightLocale
import XCTest

/// `vectors/locale`, answered by the module.
final class LocaleTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("locale")) { .ok(try LocaleTests.answer($0.input)) }
    }

    func testATagErrorKeepsWhatItsEngineSaid() {
        XCTAssertThrowsError(try LanguageTag("en-$")) {
            XCTAssertEqual(
                ($0 as? TagError)?.said,
                .object([
                    JSON.Member("id", "locale.tag.malformed"),
                    JSON.Member("arguments", .object([JSON.Member("subtag", .null)])),
                ])
            )
        }
    }

    private static let sides: Set<String> = ["available", "spelling", "base64", "language"]

    private static func answer(_ input: JSON) throws -> JSON {
        let question = try input.asked(beside: sides)
        let isBase64 = input["base64"]?.asBool ?? false
        return try input.at(question).eachText { text in
            var bytes = Array(text.utf8)
            if isBase64 {
                guard ["parse", "accept", "read", "spelled"].contains(question), let read = Data(base64Encoded: text)
                else { throw Unanswerable("\(question) is not asked of bytes") }
                bytes = [UInt8](read)
            }
            do {
                return try asked(question, text, bytes, input)
            } catch let refused as TagError {
                return .error(refused.kind)
            }
        }
    }

    private static func available(_ input: JSON) throws -> [LanguageTag] {
        try (input["available"]?.asTexts ?? []).map { try LanguageTag($0) }
    }

    private static func listed(_ text: String) -> [String] { text.components(separatedBy: ", ") }

    private static func spelling(_ input: JSON) throws -> Spelling {
        guard let spelling = Spelling(rawValue: try input.string("spelling")) else { throw Unanswerable("no spelling") }
        return spelling
    }

    private static func texts(_ items: [some CustomStringConvertible]) -> JSON { .texts(items.map(\.description)) }

    private static func asked(_ question: String, _ text: String, _ bytes: [UInt8], _ input: JSON) throws -> JSON {
        switch question {
        case "parse": return try parsed(bytes)
        case "canonical":
            let canonical = try LanguageTag(text).canonical()
            guard try canonical.canonical() == canonical else { throw Unanswerable("\(canonical) is not its own form") }
            return .text(canonical.description)
        case "validate":
            try LanguageTag(text).validate()
            return true
        case "fallbacks": return texts(try LanguageTag.fallbacks(try listed(text).map { try LanguageTag($0) }))
        case "filter":
            let ranges = try listed(text).map { try LanguageRange($0) }
            return texts(try LanguageTag.filter(ranges, available: try available(input)))
        case "lookup":
            let ranges = try listed(text).map { try LanguageRange($0) }
            return .optional(try LanguageTag.lookup(ranges, available: try available(input))?.description)
        case "accept":
            let accept = try AcceptLanguage(utf8: bytes)
            return [
                "ranges": texts(accept.ranges), "refused": texts(accept.refused),
                "lookup": .optional(try accept.lookup(try available(input))?.description),
            ]
        case "read":
            let spelling = try LocaleTests.spelling(input)
            let tag = try LanguageTag(utf8: bytes, spelled: spelling)
            return ["tag": .text(tag.description), "written": .text(try tag.spelled(spelling))]
        case "write":
            let spelling = try LocaleTests.spelling(input)
            let tag = try LanguageTag(text)
            let written = try tag.spelled(spelling)
            guard try LanguageTag(written, spelled: spelling) == tag else {
                throw Unanswerable("\(written) is read back as another tag")
            }
            return .text(written)
        case "spelled":
            let (tag, spelling) = try LanguageTag.spelled(utf8: bytes)
            return [
                "tag": .text(tag.description), "spelling": .text(spelling.rawValue),
                "written": .text(try tag.spelled(spelling)),
            ]
        default: return try told(question, text, input)
        }
    }

    private static func told(_ question: String, _ text: String, _ input: JSON) throws -> JSON {
        switch question {
        case "likely": return try likely(text)
        case "shortened": return .texts(try LanguageTag.shortened(text))
        case "names":
            let tag = try LanguageTag(text)
            return ["english": .optional(try tag.englishName()), "own": .optional(try tag.ownName())]
        case "named": return .optional(try LanguageTag.named(text)?.description)
        case "direction": return .text(try LanguageTag(text).direction().rawValue)
        case "iso_639_1": return .bool(try LanguageTag.isISO6391(text))
        case "address_words": return addressing(try LanguageTag(text).addressing())
        case "address_marks":
            return try marks(try LanguageTag(try input.string("language")).addressMarks(in: text), Array(text.utf8))
        default: throw Unanswerable("\(question) is nothing to ask")
        }
    }

    /// The parts of a tag. A range is refused for its length and its bytes as
    /// a tag is.
    private static func parsed(_ bytes: [UInt8]) throws -> JSON {
        do {
            return try LanguageTag(utf8: bytes).writtenParts()
        } catch let refused as TagError {
            if ["too_long", "not_utf8"].contains(refused.kind) {
                XCTAssertThrowsError(try LanguageRange(utf8: bytes)) {
                    XCTAssertEqual(($0 as? TagError)?.kind, refused.kind)
                }
            }
            throw refused
        }
    }

    private static func either(_ work: () throws -> LanguageTag) throws -> JSON {
        do {
            return .text(try work().description)
        } catch let refused as TagError {
            return .error(refused.kind)
        }
    }

    private static func likely(_ text: String) throws -> JSON {
        let tag = try LanguageTag(text)
        let most = try either { try tag.maximized() }
        let least = try either { try tag.minimized() }
        if let most = most.asText, let least = least.asText {
            guard try LanguageTag(least).maximized().description == most,
                try LanguageTag(most).minimized().description == least
            else { throw Unanswerable("maximizing and minimizing \(text) are not each the other's way back") }
        }
        return ["maximize": most, "minimize": least]
    }

    private static func addressing(_ addressing: Addressing) -> JSON {
        func words(_ words: [AddressWord]) -> JSON {
            .list(
                words.map { word in
                    [
                        "word": .text(word.word), "exact": .bool(word.isExact), "ambiguous": .bool(word.isAmbiguous),
                        "ambiguous_at_start": .bool(word.isAmbiguousAtStart),
                    ]
                })
        }
        switch addressing {
        case .words(let formal, let informal):
            return ["addressing": "words", "formal": words(formal), "informal": words(informal)]
        case .oneWay: return ["addressing": "one_way"]
        case .unknown: return ["addressing": "unknown"]
        }
    }

    private static func marks(_ found: AddressMarks, _ text: [UInt8]) throws -> JSON {
        switch found {
        case .oneWay: return ["addressing": "one_way"]
        case .unknown: return ["addressing": "unknown"]
        case .marks(let marks):
            let listed = try marks.map { mark -> JSON in
                let there = String(decoding: text[mark.utf8Range], as: UTF8.self)
                guard there.lowercased() == mark.word.lowercased() else {
                    throw Unanswerable("\(there) at \(mark.utf8Range) is not \(mark.word)")
                }
                return [
                    "address": .text(mark.address.rawValue), "word": .text(mark.word),
                    "ambiguous": .bool(mark.isAmbiguous), "start": .whole(mark.utf8Range.lowerBound),
                    "end": .whole(mark.utf8Range.upperBound),
                ]
            }
            return ["addressing": "words", "marks": .list(listed)]
        }
    }

    func testARangeMatchesWhatIsAsSpecificAsItAsks() throws {
        let belgian = try LanguageTag("nl-BE")
        XCTAssertTrue(try LanguageRange("nl").matches(belgian))
        XCTAssertFalse(try LanguageRange("nl-NL").matches(belgian))
        XCTAssertEqual(try LanguageRange(of: belgian), try LanguageRange("nl-BE"))
    }
}
