import Lunarlight
import LunarlightProblem
import XCTest

/// `vectors/problem`, answered by the module.
final class ProblemTests: XCTestCase {
    func testEveryVectorIsAnsweredAsItExpects() throws {
        // The module takes texts and says no message, so told/ is marked as
        // the bridge's to pass over.
        let vectors = try Vectors.read("problem")
        answerEvery(vectors) { vector in
            do {
                return .ok(try ProblemTests.answer(vector))
            } catch let said as EngineError where said.kind != EngineError.fault {
                return .error(said.kind)
            }
        }
    }

    private static func declared(_ given: JSON) throws -> DeclaredCode {
        guard let status = given["status"]?.asInt else { throw Unanswerable("a code has a status") }
        var declared = DeclaredCode(
            try given.string("code"), status: UInt16(status), title: try given.string("title"),
            docs: try given.string("docs"), index: given["index"]?.asText,
            severity: given["severity"]?.asText.flatMap(Severity.init(rawValue:)),
            exit: given["exit"]?.asInt.map { UInt8($0) })
        declared.means = given["means"]?.asText
        return declared
    }

    private static func state(_ given: JSON?) throws -> Problem.State {
        guard let word = given?.asText else { return .actionable }
        guard let state = Problem.State(rawValue: word) else { throw Unanswerable("\(word) is no state") }
        return state
    }

    private static func step(_ given: JSON) throws -> Problem.Step {
        let word = try given.string("came")
        guard let came = Problem.Step.Came(rawValue: word) else { throw Unanswerable("no step comes to \(word)") }
        return Problem.Step(
            try given.string("name"), came, because: given["because"]?.asText,
            isLasting: given["lasting"]?.asBool ?? false)
    }

    private static func problem(_ given: JSON) throws -> Problem {
        var cause: Problem?
        if let below = given["cause"], below.members != nil { cause = try problem(below) }
        var problem = Problem(
            try declared(given.at("declared")), what: try given.string("what"), means: try given.string("means"),
            todo: try given.string("todo"), detail: given["detail"]?.asText,
            retryAfter: given["retry_after_ms"]?.asInt.map { .milliseconds($0) }, cause: cause)
        problem.members = try (given["members"]?.items ?? []).map { pair -> Problem.Member in
            guard let texts = pair.asTexts, texts.count == 2 else { throw Unanswerable("a member is two texts") }
            return Problem.Member(texts[0], json: texts[1])
        }
        problem.state = try state(given["state"])
        problem.todoAt = given["todo_at"]?.asText
        problem.remedies = try (given["remedies"]?.items ?? []).map {
            Problem.Remedy(try $0.string("action"), at: $0["place"]?.asText)
        }
        problem.steps = try (given["steps"]?.items ?? []).map(step)
        problem.marksDetail = given["marking_detail"]?.asBool ?? false
        return problem
    }

    private static func answer(_ vector: Vector) throws -> JSON {
        let input = vector.input
        switch vector.kind {
        case "document":
            let document = try problem(input.at("problem")).document()
            return [
                "document": try JSON(reading: Array(document.json.utf8)), "text": .text(document.json),
                "exit": .whole(document.exit),
            ]
        case "folded":
            let folded = try Problem.folded(try (input["problems"]?.items ?? []).map(problem))
            return .list(
                folded.map { one in
                    [
                        "code": .text(one.code), "what": .text(one.what), "times": .whole(one.times),
                        "said": .optional(one.said),
                    ]
                })
        case "declared": return .bool(try declared(input).isExplained())
        case "retry": return try retried(input)
        default: throw Unanswerable("\(vector.kind) is no kind of case")
        }
    }

    private static func retried(_ input: JSON) throws -> JSON {
        let given = input.at("retry")
        guard let attempts = given["attempts"]?.asInt, let attempt = input["attempt"]?.asInt else {
            throw Unanswerable("a retry has attempts")
        }
        var backoff: Retry.Backoff?
        if let waits = given["backoff"], let first = waits["first_ms"]?.asInt, let longest = waits["longest_ms"]?.asInt
        {
            backoff = Retry.Backoff(
                first: .milliseconds(first), longest: .milliseconds(longest),
                isJittered: waits["jitter"]?.asBool ?? false)
        }
        let draw = input["draw"]?.asInt.map { UInt64($0) }
        switch try Retry(attempts: UInt32(attempts), backoff: backoff).after(UInt32(attempt), draw: draw) {
        case .again(let wait): return ["wait_ms": .whole(wait.wholeMillis), "said": .null]
        case .givenUp(let said): return ["wait_ms": .null, "said": .optional(said)]
        }
    }

    func testARemedyAndAStepAreShownWithoutTheirTexts() {
        let remedy = Problem.Remedy("Call hunter2.", at: "/orders/hunter2")
        let step = Problem.Step("hunter2", .notReached, because: "hunter2", isLasting: true)
        for one in shown(remedy) + shown(step) { XCTAssertFalse(one.contains("hunter2"), one) }
        XCTAssertEqual(["\(remedy)", "\(step)"], ["Remedy", "Step(not_reached)"])
    }

    func testAJitteredWaitIsDrawnWithinItsHalf() throws {
        let retry = Retry(
            attempts: 9, backoff: Retry.Backoff(first: .seconds(1), longest: .seconds(1), isJittered: true))
        guard case .again(let wait) = try retry.after(1) else { return XCTFail("a first failure is tried again") }
        XCTAssertTrue((500...1000).contains(wait.wholeMillis), "\(wait)")
    }
}
