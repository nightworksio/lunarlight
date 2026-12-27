import Foundation

/// An instant as the engine is handed one, and as it writes one.
package enum Instant {
    /// The milliseconds since the Unix epoch, to the microsecond.
    package static func millis(_ date: Date) -> Double {
        (date.timeIntervalSince1970 * 1_000_000).rounded() / 1000
    }

    /// The first second the engine holds and the last of a year of four
    /// digits: an instant past either is written as it.
    private static let seconds = -377_705_023_201.0...253_402_300_799.0

    /// `date` in RFC 3339, in UTC, to the microsecond: a `Date` is a double,
    /// which holds no more of an instant of this century.
    package static func written(_ date: Date) -> String {
        let given = date.timeIntervalSince1970
        let held = given.isNaN ? 0 : min(max(given, seconds.lowerBound), seconds.upperBound)
        let micros = Int64((held * 1_000_000).rounded())
        let (second, fraction) = parted(micros, 1_000_000)
        let (day, within) = parted(second, 86_400)
        let (year, month, dayOfMonth) = civil(day)
        let clock = "\(digits(within / 3600, 2)):\(digits(within / 60 % 60, 2)):\(digits(within % 60, 2))"
        let past = fraction == 0 ? "" : ".\(digits(fraction, 6))"
        // A year before 0 has a sign and six digits, as ISO 8601 writes it.
        let written = year < 0 ? "-\(digits(-year, 6))" : digits(year, 4)
        return "\(written)-\(digits(month, 2))-\(digits(dayOfMonth, 2))T\(clock)\(past)Z"
    }

    /// The instant `text` writes in RFC 3339, `nil` where it writes none.
    package static func read(_ text: String) -> Date? {
        var bytes = Array(text.utf8)
        var sign: Int64 = 1
        if bytes.first == UInt8(ascii: "-") {
            // A year before 0, whose two digits more are read as nothing.
            guard bytes.starts(with: "-00".utf8) else { return nil }
            bytes.removeFirst(3)
            sign = -1
        }
        guard bytes.count >= 20, bytes[4] == UInt8(ascii: "-"), bytes[7] == UInt8(ascii: "-"),
            bytes[10] | 0x20 == UInt8(ascii: "t"), bytes[13] == UInt8(ascii: ":"), bytes[16] == UInt8(ascii: ":"),
            let era = number(bytes[0..<4]), let month = number(bytes[5..<7]), let day = number(bytes[8..<10]),
            let hour = number(bytes[11..<13]), let minute = number(bytes[14..<16]),
            let second = number(bytes[17..<19]), (1...12).contains(month),
            hour < 24, minute < 60, second <= 60
        else { return nil }
        let year = sign * era
        // A day its month has not is another date's.
        let date = days(year, month, day)
        guard civil(date) == (year, month, day) else { return nil }
        var at = 19
        var fraction = 0.0
        if bytes[at] == UInt8(ascii: ".") {
            let start = at + 1
            at = bytes[start...].firstIndex { $0 < UInt8(ascii: "0") || $0 > UInt8(ascii: "9") } ?? bytes.count
            guard at > start, let read = Double("0." + String(decoding: bytes[start..<at], as: UTF8.self)) else {
                return nil
            }
            fraction = read
        }
        guard let ahead = offset(bytes[at...]) else { return nil }
        let whole = date * 86_400 + hour * 3600 + minute * 60 + second - ahead
        return Date(timeIntervalSince1970: Double(whole) + fraction)
    }

    /// The seconds an offset such as `Z` or `+02:00` is ahead of UTC.
    private static func offset(_ bytes: ArraySlice<UInt8>) -> Int64? {
        let held = Array(bytes)
        if held.count == 1, held[0] | 0x20 == UInt8(ascii: "z") { return 0 }
        guard held.count == 6, held[3] == UInt8(ascii: ":"), let hours = number(held[1..<3]),
            let minutes = number(held[4..<6]), hours < 24, minutes < 60
        else { return nil }
        let ahead = hours * 3600 + minutes * 60
        switch held[0] {
        case UInt8(ascii: "+"): return ahead
        case UInt8(ascii: "-"): return -ahead
        default: return nil
        }
    }

    /// The number the digits of `bytes` write, `nil` where one is no digit.
    private static func number(_ bytes: ArraySlice<UInt8>) -> Int64? {
        var value: Int64 = 0
        for byte in bytes {
            guard byte >= UInt8(ascii: "0"), byte <= UInt8(ascii: "9") else { return nil }
            value = value * 10 + Int64(byte - UInt8(ascii: "0"))
        }
        return value
    }

    private static func digits(_ number: Int64, _ width: Int) -> String {
        let written = String(number)
        return String(repeating: "0", count: max(width - written.count, 0)) + written
    }

    /// How many whole `parts` are in `value`, rounded down, and what is left.
    private static func parted(_ value: Int64, _ part: Int64) -> (whole: Int64, left: Int64) {
        let left = value % part
        return left < 0 ? (value / part - 1, left + part) : (value / part, left)
    }

    /// The days from 1970-01-01 to a date of the Gregorian calendar, counted
    /// in years that begin in March, so that a leap day is a year's last.
    private static func days(_ year: Int64, _ month: Int64, _ day: Int64) -> Int64 {
        let shifted = month <= 2 ? year - 1 : year
        let (era, ofEra) = parted(shifted, 400)
        let ofYear = (153 * ((month + 9) % 12) + 2) / 5 + day - 1
        return era * 146_097 + ofEra * 365 + ofEra / 4 - ofEra / 100 + ofYear - 719_468
    }

    /// The date `day` days after 1970-01-01, as ``days(_:_:_:)`` counts them.
    private static func civil(_ day: Int64) -> (year: Int64, month: Int64, day: Int64) {
        let (era, ofEra) = parted(day + 719_468, 146_097)
        let year = (ofEra - ofEra / 1460 + ofEra / 36_524 - ofEra / 146_096) / 365
        let ofYear = ofEra - (365 * year + year / 4 - year / 100)
        let march = (5 * ofYear + 2) / 153
        let month = (march + 2) % 12 + 1
        return (era * 400 + year + (month <= 2 ? 1 : 0), month, ofYear - (153 * march + 2) / 5 + 1)
    }
}

extension Duration {
    /// The whole seconds, those of a duration below none among them, and
    /// what is left dropped.
    package var wholeSeconds: Int64 { components.seconds }

    /// The seconds, as the engine reads a length of time.
    package var inSeconds: Double {
        Double(components.seconds) + Double(components.attoseconds) / 1e18
    }

    /// The whole milliseconds, none for a duration below none, and the most
    /// there are for one too long to count them.
    package var wholeMillis: Int64 {
        guard components.seconds >= 0, components.attoseconds >= 0 else { return 0 }
        let (seconds, past) = components.seconds.multipliedReportingOverflow(by: 1000)
        let (whole, beyond) = seconds.addingReportingOverflow(components.attoseconds / 1_000_000_000_000_000)
        return past || beyond ? Int64.max : whole
    }
}
