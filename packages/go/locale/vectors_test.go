package locale_test

import (
	"context"
	"encoding/base64"
	"errors"
	"fmt"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/locale"
)

// Every vector of vectors/locale/, answered through this package as the
// bridge's own runner answers it. An input asks one thing of each of a
// list of texts, and the answer is under each text.

// listed is the texts of a list such as `nl-BE, en`.
func listed(text string) []string {
	return strings.Split(text, ", ")
}

// tags is the tags texts write.
func tags(texts []string) ([]*locale.Tag, error) {
	made := make([]*locale.Tag, 0, len(texts))
	for _, text := range texts {
		tag, err := locale.ParseTag(context.Background(), text)
		if err != nil {
			return nil, err
		}
		made = append(made, tag)
	}
	return made, nil
}

// ranges is the ranges of a list such as `nl-BE, en`.
func ranges(text string) ([]*locale.Range, error) {
	var made []*locale.Range
	for _, one := range listed(text) {
		parsed, err := locale.ParseRange(context.Background(), one)
		if err != nil {
			return nil, err
		}
		made = append(made, parsed)
	}
	return made, nil
}

// kind is the kind of a refusal of this package's own, and false for any
// other failure.
func kind(err error) (string, bool) {
	var refused *locale.TagError
	if errors.As(err, &refused) {
		return refused.Kind(), true
	}
	return "", false
}

// parse is the parts of the tag data writes. A range is refused for its
// length and its bytes as a tag is.
func parse(data string) (any, error) {
	tag, err := locale.ParseTag(context.Background(), data)
	if said, ok := kind(err); ok && (said == "too_long" || said == "not_utf8") {
		_, also := locale.ParseRange(context.Background(), data)
		if alsoKind, _ := kind(also); alsoKind != said {
			return nil, fmt.Errorf("the range is answered %v, and the tag %s", also, said)
		}
	}
	if err != nil {
		return nil, err
	}
	return tag.Parts(context.Background())
}

// canonical is the canonical form of text, which is its own.
func canonical(text string) (any, error) {
	tag, err := locale.ParseTag(context.Background(), text)
	if err != nil {
		return nil, err
	}
	made, err := tag.Canonical(context.Background())
	if err != nil {
		return nil, err
	}
	again, err := made.Canonical(context.Background())
	if err != nil || !again.Equal(made) {
		return nil, fmt.Errorf("the canonical form of %s is not its own: %v", made, err)
	}
	return made.Text(), nil
}

// accepted is what a header asks for, and the tag of available it finds
// best.
func accepted(header string, available []string) (any, error) {
	accept, err := locale.ReadAcceptLanguage(context.Background(), header)
	if err != nil {
		return nil, err
	}
	offered, err := tags(available)
	if err != nil {
		return nil, err
	}
	found, errLookup := accept.Lookup(context.Background(), offered)
	asked, errRanges := accept.Ranges(context.Background())
	refused, errRefused := accept.Refused(context.Background())
	if err := errors.Join(errLookup, errRanges, errRefused); err != nil {
		return nil, err
	}
	answer := map[string]any{"ranges": texts(asked), "refused": texts(refused), "lookup": nil}
	if found != nil {
		answer["lookup"] = found.Text()
	}
	return answer, nil
}

// texts is the text of each range.
func texts(ranges []*locale.Range) []string {
	out := make([]string, 0, len(ranges))
	for _, one := range ranges {
		out = append(out, one.Text())
	}
	return out
}

// written is the tag and how spelling spells it.
func written(spelling locale.Spelling, tag *locale.Tag, err error) (any, error) {
	if err != nil {
		return nil, err
	}
	said, err := tag.Spelled(context.Background(), spelling)
	return map[string]any{"tag": tag.Text(), "written": said}, err
}

// spelled is the tag data spells in whichever system wrote it.
func spelled(data string) (any, error) {
	tag, spelling, err := locale.ReadAnySpelled(context.Background(), data)
	if err != nil {
		return nil, err
	}
	said, err := tag.Spelled(context.Background(), spelling)
	return map[string]any{"tag": tag.Text(), "spelling": string(spelling), "written": said}, err
}

// write is text spelled as spelling spells it, which is read back as the
// same tag.
func write(spelling locale.Spelling, text string) (any, error) {
	tag, err := locale.ParseTag(context.Background(), text)
	if err != nil {
		return nil, err
	}
	made, err := tag.Spelled(context.Background(), spelling)
	if err != nil {
		return nil, err
	}
	back, err := locale.ReadSpelled(context.Background(), spelling, made)
	if err != nil || !back.Equal(tag) {
		return nil, fmt.Errorf("%s is read back as %v: %v", made, back, err)
	}
	return made, nil
}

// either is the text of the tag made answers, or the kind it is refused
// with.
func either(made func(context.Context) (*locale.Tag, error)) (any, error) {
	tag, err := made(context.Background())
	if said, ok := kind(err); ok {
		return map[string]any{"error": said}, nil
	}
	if err != nil {
		return nil, err
	}
	return tag.Text(), nil
}

// likely is text maximized and minimized, each the other's way back.
func likely(text string) (any, error) {
	tag, err := locale.ParseTag(context.Background(), text)
	if err != nil {
		return nil, err
	}
	most, errMost := either(tag.Maximize)
	least, errLeast := either(tag.Minimize)
	if err := errors.Join(errMost, errLeast); err != nil {
		return nil, err
	}
	mostText, isMost := most.(string)
	leastText, isLeast := least.(string)
	if isMost && isLeast {
		back, errBack := locale.ParseTag(context.Background(), leastText)
		forth, errForth := locale.ParseTag(context.Background(), mostText)
		if err := errors.Join(errBack, errForth); err != nil {
			return nil, err
		}
		maximized, errMax := back.Maximize(context.Background())
		minimized, errMin := forth.Minimize(context.Background())
		if errors.Join(errMax, errMin) != nil || maximized.Text() != mostText || minimized.Text() != leastText {
			return nil, fmt.Errorf("%s: maximizing and minimizing are not each the other's way back", text)
		}
	}
	return map[string]any{"maximize": most, "minimize": least}, nil
}

// optional is text where found, and nothing otherwise.
func optional(text string, found bool, err error) (any, error) {
	if !found {
		return nil, err
	}
	return text, err
}

// asks is what each question answers of one text, for available, spelling
// and language.
func asks(available []string, spelling locale.Spelling, language string) map[string]func(string) (any, error) {
	return map[string]func(string) (any, error){
		"parse":     parse,
		"canonical": canonical,
		"validate": func(text string) (any, error) {
			tag, err := locale.ParseTag(context.Background(), text)
			if err != nil {
				return nil, err
			}
			return true, tag.Validate(context.Background())
		},
		"fallbacks": func(text string) (any, error) {
			given, err := tags(listed(text))
			if err != nil {
				return nil, err
			}
			found, err := locale.Fallbacks(context.Background(), given)
			return textsOfTags(found), err
		},
		"filter": func(text string) (any, error) {
			asked, errRanges := ranges(text)
			offered, errTags := tags(available)
			if err := errors.Join(errRanges, errTags); err != nil {
				return nil, err
			}
			found, err := locale.Filter(context.Background(), asked, offered)
			return textsOfTags(found), err
		},
		"lookup": func(text string) (any, error) {
			asked, errRanges := ranges(text)
			offered, errTags := tags(available)
			if err := errors.Join(errRanges, errTags); err != nil {
				return nil, err
			}
			found, err := locale.Lookup(context.Background(), asked, offered)
			if found == nil {
				return nil, err
			}
			return found.Text(), err
		},
		"accept": func(text string) (any, error) { return accepted(text, available) },
		"read": func(text string) (any, error) {
			tag, err := locale.ReadSpelled(context.Background(), spelling, text)
			return written(spelling, tag, err)
		},
		"write":   func(text string) (any, error) { return write(spelling, text) },
		"spelled": spelled,
		"likely":  likely,
		"shortened": func(text string) (any, error) {
			return locale.Shortened(context.Background(), text)
		},
		"names": func(text string) (any, error) {
			tag, err := locale.ParseTag(context.Background(), text)
			if err != nil {
				return nil, err
			}
			english, errEnglish := optional(tag.EnglishName(context.Background()))
			own, errOwn := optional(tag.OwnName(context.Background()))
			return map[string]any{"english": english, "own": own}, errors.Join(errEnglish, errOwn)
		},
		"named": func(text string) (any, error) {
			found, ok, err := locale.Named(context.Background(), text)
			if !ok {
				return nil, err
			}
			return found.Text(), err
		},
		"direction": func(text string) (any, error) {
			tag, err := locale.ParseTag(context.Background(), text)
			if err != nil {
				return nil, err
			}
			direction, err := tag.Direction(context.Background())
			return string(direction), err
		},
		"iso_639_1": func(text string) (any, error) { return locale.IsISO6391(context.Background(), text) },
		"address_words": func(text string) (any, error) {
			tag, err := locale.ParseTag(context.Background(), text)
			if err != nil {
				return nil, err
			}
			return tag.Addressing(context.Background())
		},
		"address_marks": func(text string) (any, error) { return addressMarks(language, text) },
	}
}

// addressMarks is the words of address in text for language, each of which
// is where its bytes say: the text there is the word, in any case.
func addressMarks(language, text string) (any, error) {
	tag, err := locale.ParseTag(context.Background(), language)
	if err != nil {
		return nil, err
	}
	found, err := tag.AddressMarks(context.Background(), text)
	if err != nil {
		return nil, err
	}
	for _, mark := range found.Marks {
		if there := text[mark.Start:mark.End]; !strings.EqualFold(there, mark.Word) {
			return nil, fmt.Errorf("%q at %d is not %q", there, mark.Start, mark.Word)
		}
	}
	return found, nil
}

// textsOfTags is the text of each tag.
func textsOfTags(found []*locale.Tag) []string {
	out := make([]string, 0, len(found))
	for _, one := range found {
		out = append(out, one.Text())
	}
	return out
}

// each is what answer gives for each of the texts, under the text.
func each(given any, answer func(string) (any, error)) (any, error) {
	held, ok := vectors.Texts(given)
	if !ok {
		return nil, fmt.Errorf("%v is no list of texts", given)
	}
	answers := map[string]any{}
	for _, text := range held {
		answered, err := answer(text)
		if said, ok := kind(err); ok {
			answers[text] = map[string]any{"error": said}
			continue
		}
		if err != nil {
			return nil, fmt.Errorf("%q: %w", text, err)
		}
		answers[text] = answered
	}
	return answers, nil
}

// answer is what this package answers for given.
func answer(given map[string]any) (any, error) {
	available, ok := vectors.Texts(given["available"])
	if !ok {
		return nil, fmt.Errorf("available is no list of texts")
	}
	written, _ := given["spelling"].(string)
	spelling := locale.Spelling(written)
	var asked []string
	for key := range given {
		if key != "available" && key != "spelling" && key != "base64" && key != "language" {
			asked = append(asked, key)
		}
	}
	if len(asked) != 1 {
		return nil, fmt.Errorf("%v asks other than one thing", asked)
	}
	question, held := asked[0], given[asked[0]]
	language, _ := given["language"].(string)
	every := asks(available, spelling, language)
	if given["base64"] == true {
		answer, ok := map[string]func(string) (any, error){
			"parse": parse, "accept": every["accept"], "read": every["read"], "spelled": spelled,
		}[question]
		if !ok {
			return nil, fmt.Errorf("%s is not asked of bytes", question)
		}
		return each(held, func(text string) (any, error) {
			raw, err := base64.StdEncoding.Strict().DecodeString(text)
			if err != nil {
				return nil, err
			}
			return answer(string(raw))
		})
	}
	ask, ok := every[question]
	if !ok {
		return nil, fmt.Errorf("%s is nothing to ask", question)
	}
	return each(held, ask)
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Read(t, "locale"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "locale", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(given)
		return expected, map[string]any{"ok": answered}, err
	})
}
