package secret

import "strings"

// ahead is where in a text the next of what is looked for is, asked for
// places that only grow, so no byte is looked at twice however often it is
// asked.
type ahead struct {
	text   string
	find   func(string) int
	at     int
	looked int
}

// first is where the first from start on is, or the length of the text.
func (a *ahead) first(start int) int {
	if a.at < start {
		a.at = len(a.text)
		if found := a.find(a.text[start:]); found >= 0 {
			a.at = start + found
		}
		a.looked += a.at - start + 1
	}
	return a.at
}

// lastAt is where the last `@` in front of an end is, looked for once for
// each end.
type lastAt struct {
	ends, at, looked int
}

// within is the last `@` of text from start to ends, and whether there is
// one.
func (l *lastAt) within(text string, start, ends int) (int, bool) {
	if l.ends != ends {
		l.ends, l.at = ends, -1
		if found := strings.LastIndexByte(text[start:ends], '@'); found >= 0 {
			l.at = start + found
		}
		l.looked += ends - start
	}
	return l.at, l.at >= start
}

// logins is the logins in a text, each asked for by where an address's `://`
// ends, for places that only grow: a text of many addresses is read once,
// and not once for each of them.
//
// Where a segment ends is asked ahead of them. After an escaped `@` that
// closes no login, since it stands in what a segment is given, an address that
// opens in front of it is read on from there, so it may lose more than its
// login, and never less.
type logins struct {
	text string

	paths, colons, noDigits, closes, addresses, whites, hostEnds ahead

	authority, host lastAt
}

// loginsOf is the logins in text.
func loginsOf(text string) *logins {
	look := func(find func(string) int) ahead { return ahead{text: text, find: find, at: -1} }
	where := func(wanted func(rune) bool) ahead {
		return look(func(rest string) int { return strings.IndexFunc(rest, wanted) })
	}
	of := func(sought string) ahead {
		return look(func(rest string) int { return strings.Index(rest, sought) })
	}
	return &logins{
		text:      text,
		paths:     where(endsAuthority),
		colons:    of(":"),
		noDigits:  where(func(r rune) bool { return r < '0' || r > '9' }),
		closes:    of("@"),
		addresses: of("://"),
		whites:    where(isWhite),
		hostEnds:  where(func(r rune) bool { return endsAuthority(r) || isWhite(r) }),
		authority: lastAt{ends: -1, at: -1},
		host:      lastAt{ends: -1, at: -1},
	}
}

// ends is where the login ends in what follows an address's `://`, from start
// on: at the `@` that closes it, or nothing where the address carries none.
//
// Where the authority holds no `@`, an authority of `<name>:<password>`
// followed in the same word by an `@` is a password cut short by a `/`,
// `?` or `#` it should have encoded, and the login runs to the last `@` in
// front of the host. An authority without a colon is a host, one whose
// colon is followed only by digits is a host and its port, and one that
// opens on `[` is an IPv6 address.
func (l *logins) ends(start int) (int, bool) {
	ends := l.paths.first(start)
	if at, ok := l.authority.within(l.text, start, ends); ok {
		return at, true
	}
	colon := l.colons.first(start)
	if colon >= ends || l.text[start] == '[' || l.noDigits.first(colon+1) >= ends {
		return 0, false
	}
	// The `@` has to stand in the same word and in front of any other
	// address.
	at := l.closes.first(ends)
	if at == len(l.text) || l.whites.first(ends) < at || l.addresses.first(ends) < at {
		return 0, false
	}
	// From there the host is read as an authority is, within the word.
	if more, ok := l.host.within(l.text, at+1, l.hostEnds.first(at+1)); ok {
		return more, true
	}
	return at, true
}

// looked is how many bytes were looked at.
func (l *logins) looked() int {
	sum := l.authority.looked + l.host.looked
	for _, one := range []ahead{l.paths, l.colons, l.noDigits, l.closes, l.addresses, l.whites, l.hostEnds} {
		sum += one.looked
	}
	return sum
}
