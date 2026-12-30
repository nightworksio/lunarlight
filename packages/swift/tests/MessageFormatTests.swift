import Lunarlight
import LunarlightMessageFormat
import XCTest

/// `vectors/messageformat`, answered by the module.
final class MessageFormatTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        answerEvery(try Vectors.read("messageformat")) { .ok(try MessageFormatTests.answer($0)) }
    }

    private static func answer(_ vector: Vector) throws -> JSON {
        let input = vector.input
        let question = try input.asked(beside: ["syntax"])
        let held = input.at(question)
        guard let syntax = Syntax(rawValue: input["syntax"]?.asText ?? "mf2") else { throw Unanswerable("no syntax") }
        switch question {
        case "parse": return try held.eachText { try parsed($0, syntax) }
        case "arguments":
            return try held.eachText { text in
                let arguments = try Message(text, syntax).arguments()
                return .object(
                    arguments.map { name, one in
                        let place = one.utf8Range
                        return JSON.Member(
                            name, [.texts(one.kinds), .whole(place.lowerBound), .whole(place.upperBound)])
                    })
            }
        case "check":
            return try held.eachMember { locale, messages in
                try messages.eachText { findings(try Message($0, syntax).check(for: locale)) }
            }
        case "compare":
            return try held.eachMember { source, messages in
                let source = try Message(source, syntax)
                return try messages.eachText { findings(try Message($0, syntax).compare(with: source)) }
            }
        case "pseudo": return try pseudo(held) { try $0.written($1, syntax) }
        case "pseudo_laravel": return try pseudo(held) { try $0.written(laravel: $1) }
        case "pseudo_keeping": return try keeping(held) { try $0.written($1, keeping: $2) }
        case "pseudo_write_keeping": return try keeping(held) { try $0.written($1, syntax, keeping: $2) }
        case "pseudo_laravel_keeping": return try keeping(held) { try $0.written(laravel: $1, keeping: $2) }
        case "format":
            let asked = held.items ?? []
            let wanted = vector.expect["ok"]?.items ?? []
            guard asked.count == wanted.count else { throw Unanswerable("as many messages as expectations") }
            return .list(try zip(asked, wanted).map { try formatted($0, syntax, $1) })
        default: return try plural(question, held)
        }
    }

    // MARK: Messages

    private static func problem(_ problem: MessageProblem) -> JSON {
        [
            .text(problem.kind), .whole(problem.line), .whole(problem.utf8Range.lowerBound),
            .whole(problem.utf8Range.upperBound),
        ]
    }

    private static func findings(_ findings: [Message.Finding]) -> JSON {
        .list(
            findings.map { one in
                var row: [JSON] = [
                    .text(one.kind), .text(one.name), .whole(one.utf8Range.lowerBound),
                    .whole(one.utf8Range.upperBound),
                ]
                if let meant = one.meant { row.append(.text(meant)) }
                return .list(row)
            })
    }

    private static func parsed(_ text: String, _ syntax: Syntax) throws -> JSON {
        do {
            _ = try Message(text, syntax)
            return true
        } catch let refused as UnreadableMessage {
            return .list(refused.problems.map(problem))
        }
    }

    private static func pseudo(_ groups: JSON, _ write: (Pseudo, String) throws -> String) throws -> JSON {
        .list(
            try (groups.items ?? []).map { group in
                let options = group.at("options")
                return try group.at("messages").eachText { text in
                    do {
                        return .text(try write(try pseudo(options), text))
                    } catch let refused as PseudoRefusal {
                        return [.text(refused.kind)]
                    } catch let refused as UnreadableMessage {
                        guard let first = refused.problems.first else { throw refused }
                        return problem(first)
                    }
                }
            })
    }

    private static func keeping(
        _ groups: JSON, _ write: (Pseudo, String, [Range<Int>]) throws -> String
    ) throws -> JSON {
        .list(
            try (groups.items ?? []).map { group in
                let options = group.at("options")
                return try group.at("messages").eachMember { text, ranges in
                    do {
                        let made = try pseudo(options)
                        let places = try (ranges.items ?? []).map { range in
                            guard let start = range.items?.first?.asInt, let end = range.items?.last?.asInt else {
                                throw Unanswerable("no range")
                            }
                            return (start, end)
                        }
                        // Swift has no range that ends before it starts: such a
                        // range is one past the end of any text, so that it is
                        // refused where the engine looks at the ranges.
                        let kept = places.map { $0.0 <= $0.1 ? $0.0..<$0.1 : Int.max..<Int.max }
                        return .text(try write(made, text, kept))
                    } catch let refused as PseudoRefusal {
                        return [.text(refused.kind)]
                    } catch let refused as UnreadableMessage {
                        guard let first = refused.problems.first else { throw refused }
                        return problem(first)
                    }
                }
            })
    }

    private static func pseudo(_ options: JSON) throws -> Pseudo {
        if let named = options["preset"]?.asText {
            guard let preset = Pseudo.Preset(rawValue: named) else { throw Unanswerable("no preset \(named)") }
            return try Pseudo(preset)
        }
        return try Pseudo(
            isAccented: options["accents"]?.asBool ?? false, share: options["share"]?.asInt ?? 0,
            opening: options["open"]?.asText ?? "", closing: options["close"]?.asText ?? "")
    }

    // MARK: Plurals

    private static func rules(_ kind: String, _ locale: String) throws -> PluralRules {
        switch kind {
        case "cardinal": return try PluralRules.cardinal(locale)
        case "ordinal": return try PluralRules.ordinal(locale)
        default: throw Unanswerable("\(kind) is no kind of plural")
        }
    }

    private static func plural(_ question: String, _ held: JSON) throws -> JSON {
        switch question {
        case "cardinal", "ordinal":
            return try held.eachMember { locale, numbers in
                let rules = try MessageFormatTests.rules(question, locale)
                return try numbers.eachText { .text(try rules.category(ofText: $0)) }
            }
        case "plural_samples":
            return try held.eachMember { kind, locales in
                try locales.eachText { try rules(kind, $0).writtenSamples() }
            }
        case "plural_forms": return try held.eachText { text in try forms { try PluralForms(text) } }
        case "plural_header": return try held.eachText { text in try forms { try PluralForms.inHeader(text) } }
        case "plural_evaluate":
            return try held.eachMember { value, counts in
                let forms = try PluralForms(value)
                return try counts.eachText { try evaluated(forms, $0) }
            }
        case "plural_categories":
            return try held.eachMember { locale, values in
                try values.eachText { try categories(try PluralForms($0), locale) }
            }
        default: throw Unanswerable("\(question) is nothing to ask")
        }
    }

    private static func forms(_ read: () throws -> PluralForms?) throws -> JSON {
        do {
            return .optional(try read()?.description)
        } catch let refused as UnreadableMessage {
            guard let first = refused.problems.first else { throw refused }
            return problem(first)
        }
    }

    private static func evaluated(_ forms: PluralForms, _ count: String) throws -> JSON {
        let form: Int
        do {
            form = try forms.form(forText: count)
        } catch let said as EngineError where said.kind == EngineError.request {
            return .text(said.message)
        }
        do {
            return [.text(String(try forms.evaluate(text: count))), .whole(form)]
        } catch let refused as UnevaluableForms {
            return [.text(refused.kind), .whole(form)]
        }
    }

    /// The fields of a finding, in the order a vector lists them.
    private static let fields: [String: [String]] = [
        "unevaluable": ["kind", "count", "error"],
        "out_of_range": ["kind", "count", "value"],
        "unused_form": ["kind", "form"],
        "shared_form": ["kind", "form", "categories"],
        "split_category": ["kind", "category", "forms"],
    ]

    private static func categories(_ forms: PluralForms, _ locale: String) throws -> JSON {
        let mapping = try forms.categories(for: locale)
        let findings = try (mapping["findings"]?.items ?? []).map { finding -> JSON in
            guard let fields = MessageFormatTests.fields[try finding.string("kind")] else {
                throw Unanswerable("\(finding) is unknown")
            }
            return .list(fields.map { finding.at($0) })
        }
        return ["forms": mapping.at("forms"), "names": mapping.at("names"), "findings": .list(findings)]
    }

    // MARK: Writing

    /// An answer the types of Swift cannot hold, which is one the engine
    /// refuses of a language whose types can.
    private struct Unheld: Error {}

    private static func value(_ given: JSON?) throws -> MessageValue {
        guard let given else { throw Unheld() }
        if let text = given.asText { return .text(text) }
        if let texts = given.asTexts { return .texts(texts) }
        if case .number(let written) = given { return .number(try MessageNumber(written.description)) }
        guard let written = given["number"]?.asText else { throw Unheld() }
        return .number(try MessageNumber(written))
    }

    /// Holds an object to having no member beside `names`.
    private static func only(_ names: Set<String>, _ given: JSON) throws -> [JSON.Member] {
        guard let members = given.members, members.allSatisfy({ names.contains($0.name) }) else { throw Unheld() }
        return members
    }

    private static func options(_ given: JSON?) throws -> ByName<FunctionInput> {
        guard let given else { return [:] }
        guard let members = given.members else { throw Unheld() }
        var options: ByName<FunctionInput> = [:]
        for member in members {
            _ = try only(["value", "options"], member.value)
            options[member.name] = FunctionInput(
                try value(member.value["value"]), options: try MessageFormatTests.options(member.value["options"]))
        }
        return options
    }

    private static func failure(_ kind: String?) throws -> FunctionError {
        guard let kind, let error = FunctionError(rawValue: kind) else { throw Unheld() }
        return error
    }

    private static func resolved(_ given: JSON) throws -> Resolved {
        if let text = given.asText { return Resolved(text) }
        _ = try only(["value", "text", "options", "direction", "selects", "errors"], given)
        let text: Resolved.Text
        if let written = given["text"]?.asText {
            text = .written(written)
        } else {
            guard let stopped = given["text"] else { throw Unheld() }
            _ = try only(["error"], stopped)
            text = .stopped(try failure(stopped["error"]?.asText))
        }
        var direction: Resolved.Direction?
        if let said = given["direction"], said != JSON.null {
            guard let known = said.asText.flatMap(Resolved.Direction.init(rawValue:)) else { throw Unheld() }
            direction = known
        }
        var selects = false
        if let said = given["selects"] {
            guard let flag = said.asBool else { throw Unheld() }
            selects = flag
        }
        var errors: [FunctionError] = []
        if let said = given["errors"] {
            guard let kinds = said.asTexts else { throw Unheld() }
            errors = try kinds.map { try failure($0) }
        }
        return Resolved(
            try value(given["value"]), text: text, options: try options(given["options"]), direction: direction,
            selects: selects, errors: errors)
    }

    private static func selection(_ given: JSON) throws -> FunctionSelection {
        _ = try only(["matches", "bad"], given)
        guard let matches = given["matches"]?.asTexts else { throw Unheld() }
        guard let bad = given["bad"] else { return FunctionSelection(matches: matches) }
        guard let keys = bad.asTexts else { throw Unheld() }
        return FunctionSelection(matches: matches, bad: keys)
    }

    private static let asked: Set<String> = [
        "message", "arguments", "locale", "isolate", "answer", "selection", "needs",
    ]

    private static func formatted(_ given: JSON, _ syntax: Syntax, _ wanted: JSON) throws -> JSON {
        for member in given.members ?? [] where !asked.contains(member.name) {
            throw Unanswerable("\(member.name) is nothing a message is written with")
        }
        let written: Written
        do {
            written = try outcome(given, syntax)
        } catch is Unheld {
            return ["refused": "request"]
        } catch let said as EngineError where said.kind == EngineError.request {
            return ["refused": .text(said.kind)]
        }
        return try wanted.eachMember { question, expected in
            switch question {
            case "text": return .text(written.text)
            case "parts": return .list(written.parts)
            case "errors": return .list(written.problems.map(problem))
            case "refused": return .null
            case "an_error":
                let kinds = written.problems.map(\.kind)
                let isThere = (expected.asTexts ?? []).contains { kinds.contains($0) }
                return isThere ? expected : .texts(kinds)
            default: throw Unanswerable("\(question) is nothing to ask")
            }
        }
    }

    /// A message as it was written, or what was wrong with it.
    private typealias Written = (text: String, parts: [JSON], problems: [MessageProblem])

    private static func outcome(_ given: JSON, _ syntax: Syntax) throws -> Written {
        var answering = Answering()
        if let answer = given["answer"] { answering.resolved = try resolved(answer) }
        if let selected = given["selection"] { answering.selection = try selection(selected) }
        var arguments: ByName<MessageValue> = [:]
        for member in given["arguments"]?.members ?? [] { arguments[member.name] = try value(member.value) }
        let formatter = MessageFormatter(
            locale: given["locale"]?.asText ?? "en", isolates: given["isolate"]?.asBool,
            functions: [
                "test:function": Conformance(writes: true, isSelector: true),
                "test:format": Conformance(writes: true, isSelector: false),
                "test:select": Conformance(writes: false, isSelector: true), "test:locale": Localed(),
                "test:answer": answering,
            ])
        do {
            let said = try formatter.format(try Message(try given.string("message"), syntax), arguments)
            return (said.text, said.parts, said.problems)
        } catch let refused as UnreadableMessage {
            return ("", [], refused.problems)
        }
    }
}

/// A function that answers what a vector says.
private struct Answering: MessageFunction {
    var resolved = Resolved("")
    var selection = FunctionSelection(matches: [])

    func format(_ call: FunctionCall) throws -> Resolved { resolved }

    func select(_ value: FunctionInput, keys: [String], locale: String) throws -> FunctionSelection { selection }
}

/// The functions MF2's own suite is written against.
private struct Conformance: MessageFunction {
    let writes: Bool
    let isSelector: Bool

    private func number(_ value: MessageValue) throws -> MessageNumber {
        switch value {
        case .number(let number): return number
        case .text(let text):
            do {
                return try MessageNumber(text)
            } catch let said as EngineError where said.kind == EngineError.request {
                throw FunctionError.badOperand
            }
        case .texts, .double: throw FunctionError.badOperand
        }
    }

    private func option(_ options: ByName<FunctionInput>, _ name: String) -> String {
        switch options[name]?.value {
        case nil: return ""
        case .text(let text)?: return text
        case .number(let number)?: return number.description
        case .texts?, .double?: return "[]"
        }
    }

    func format(_ call: FunctionCall) throws -> Resolved {
        guard let operand = call.operand else { throw FunctionError.badOperand }
        let number = try self.number(operand.value)
        var options = operand.options
        for (name, option) in call.options { options[name] = option }
        let sides = number.description.split(separator: ".", omittingEmptySubsequences: false)
        let text: String
        switch option(options, "decimalPlaces") {
        case "", "0": text = String(sides[0])
        case "1": text = "\(sides[0]).\(sides.count > 1 ? String(sides[1].prefix(1)) : "0")"
        default: throw FunctionError.badOption
        }
        let fails = option(options, "fails")
        let isKnown = ["", "never", "select", "format", "always"].contains(fails)
        let isStopped = !writes || fails == "format" || fails == "always"
        return Resolved(
            .number(number), text: isStopped ? .stopped(.badOption) : .written(text), options: options,
            selects: isSelector, errors: isKnown ? [] : [.badOption])
    }

    func select(_ value: FunctionInput, keys: [String], locale: String) throws -> FunctionSelection {
        let fails = option(value.options, "fails")
        if fails == "select" || fails == "always" { throw FunctionError.badSelector }
        let isOne = try number(value.value).description == "1"
        let best = option(value.options, "decimalPlaces") == "1" ? ["1.0", "1"] : ["1"]
        let bad = try keys.filter { key in
            do {
                _ = try MessageNumber(key)
                return false
            } catch let said as EngineError where said.kind == EngineError.request {
                return true
            }
        }
        return FunctionSelection(matches: isOne ? best.filter { keys.contains($0) } : [], bad: bad)
    }
}

/// A function that writes its operand and selects by the locale.
private struct Localed: MessageFunction {
    func format(_ call: FunctionCall) throws -> Resolved {
        guard let value = call.operand?.value else { throw FunctionError.badOperand }
        switch value {
        case .text(let text): return Resolved(value, text: .written(text), selects: true)
        case .number(let number): return Resolved(value, text: .written(number.description), selects: true)
        case .texts, .double: throw FunctionError.badOperand
        }
    }

    func select(_ value: FunctionInput, keys: [String], locale: String) throws -> FunctionSelection {
        FunctionSelection(matches: keys.contains(locale) ? [locale] : [])
    }
}

/// What the vectors do not say of the module.
final class MessageTests: XCTestCase {
    private struct Fails: MessageFunction {
        func format(_ call: FunctionCall) throws -> Resolved { throw Unanswerable("the store is gone") }
    }

    func testTheKindsOfAFunctionsErrorAreTheCrates() throws {
        let kinds = FunctionError.allCases.map(\.rawValue)
        XCTAssertEqual(kinds, try Vectors.tables("messageformat").strings("FUNCTION_ERROR_KINDS"))
        for kind in kinds { XCTAssertTrue(try FunctionError.isKnown(kind), kind) }
        XCTAssertFalse(try FunctionError.isKnown("no_such_kind"))
    }

    func testWhatAFunctionThrowsGivesTheWritingUp() throws {
        let formatter = MessageFormatter(locale: "en", functions: ["app:fails": Fails()])
        XCTAssertThrowsError(try formatter.format(try Message("{|x| :app:fails}", .mf2))) {
            XCTAssertEqual(($0 as? Unanswerable)?.description, "the store is gone")
        }
        let told = try MessageFormatter(locale: "en").format(try Message("Hi {$name}", .mf2), ["name": "Ada"])
        XCTAssertEqual(told.problems, [])
    }

    func testADoubleThatIsWholeIsTheWholeNumber() throws {
        let message = try Message("{n, plural, =1 {one} other {{n} files}}", .mf1)
        let formatter = MessageFormatter(locale: "en")
        XCTAssertEqual(try formatter.format(message, ["n": .double(1)]).text, "one")
        XCTAssertEqual(try formatter.format(message, ["n": .double(1.5)]).text, "1.5 files")
        XCTAssertEqual(try formatter.format(message, ["n": .double(-3)]).text, "-3 files")
        // MF2 writes the sign of a zero that has one.
        XCTAssertEqual(try formatter.format(try Message("{$n}", .mf2), ["n": .double(-0.0)]).text, "-0")
        XCTAssertThrowsError(try formatter.format(message, ["n": .double(.infinity)]))
    }
}
