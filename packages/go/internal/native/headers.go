package native

import lunarlight "github.com/nightworksio/lunarlight-go"

// Headers is headers as the engine writes them, each its name and its value.
func Headers(pairs [][2]string) []lunarlight.Header {
	headers := make([]lunarlight.Header, 0, len(pairs))
	for _, pair := range pairs {
		headers = append(headers, lunarlight.Header{Name: pair[0], Value: pair[1]})
	}
	return headers
}

// Pairs is headers as the engine reads them, each its name and its value: a
// list of none where there are none.
func Pairs(headers []lunarlight.Header) [][2]string {
	pairs := make([][2]string, 0, len(headers))
	for _, header := range headers {
		pairs = append(pairs, [2]string{header.Name, header.Value})
	}
	return pairs
}
