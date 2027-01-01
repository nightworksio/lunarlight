package main

import (
	"context"
	"fmt"
	"log"

	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

func main() {
	ctx := context.Background()
	password := secret.New("hunter2")
	redactor, err := redact.New(ctx, redact.WithKnown(password))
	if err != nil {
		log.Fatal(err)
	}
	line, err := redactor.Text(ctx, "login failed for hunter2", nil)
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println(line) // login failed for [REDACTED]
}
