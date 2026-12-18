# The `mail` vendors vectors

A message handed to a mail provider's HTTP API, and the provider's answer
read, as `lunarlight_mail::vendors` writes and reads them, held in every
language that answers them. The shapes of `input` and `expect` are written
at the head of `crates/lunarlight-mail/tests/vectors.rs`, with the rest of
`mail`'s. The cases run where the `vendors` feature is on.

`turn/` sends a message through a list of providers in turn: each request
is one `request/` holds a case of, and each answer one `answer/` does.

`message-id/` asks a provider for the `Message-ID` it wrote into a
message it sent, which Resend alone answers: `request/` the request, and
`answer/` the id its answer names or the refusal.

`request/<provider>/documented-example` is the example the provider's own
page sends, written as a message; `answer/<provider>/documented-success`
is the answer that page shows. The refusals are the provider's own codes
and statuses, each with the words its page gives it where it gives any.
Where a provider changes what it takes or answers, its page is the source
of truth, and the vectors and every implementation follow it together.

| Provider | What | Where the provider documents it |
|----------|------|---------------------------------|
| Postmark | the request, its fields, `Tag`, `Headers`, `Attachments` with `ContentID`, tracking, `MessageStream`, and its 50 recipients | [Email API](https://postmarkapp.com/developer/api/email-api) |
| Postmark | the token header, the statuses, and the error codes `10`, `100`, `300`, `406`, `1480` | [API overview](https://postmarkapp.com/developer/api/overview) |
| Postmark | `Metadata`: 10 fields, keys of 20 characters, values of 80 | [Custom metadata FAQ](https://postmarkapp.com/support/article/1125-custom-metadata-faq) |
| Resend | the request, its fields, `tags`, `attachments`, the `Idempotency-Key`, and its 50 addresses in `to` | [Send email](https://resend.com/docs/api-reference/emails/send-email) |
| Resend | an inline image's `content_id` | [Embed inline images](https://resend.com/docs/dashboard/emails/embed-inline-images) |
| Resend | the error names by status, `403 validation_error` among them, and `401 restricted_api_key`, a key that may only send | [Errors](https://resend.com/docs/api-reference/errors) |
| Resend | `GET /emails/{id}` and the email it answers with, its `message_id` a string or `null` | [Retrieve email](https://resend.com/docs/api-reference/emails/retrieve-email) |
| Mailgun | `POST /v3/{domain}/messages.mime`, its `to` and `message` fields, the options and their 16 KB | [Send an email in MIME format](https://documentation.mailgun.com/docs/mailgun/api-reference/send/mailgun/messages/post-v3--domain-name--messages-mime) |
| Mailgun | the bases of its US, EU and AU regions, and `420` for the recipients' rate | [API overview](https://documentation.mailgun.com/docs/mailgun/api-reference/api-overview) |
| Mailgun | three tags of 128 ASCII characters at most | [Tagging](https://documentation.mailgun.com/docs/mailgun/user-manual/tracking-messages/track-tagging) |
| Mailgun | Basic authentication as `api` | [Authentication](https://documentation.mailgun.com/docs/mailgun/api-reference/authentication) |
| Microsoft Graph | `sendMail` of `/me` and of a user, the message in MIME as base64 sent as `text/plain`, and `202 Accepted` with no body | [user: sendMail](https://learn.microsoft.com/en-us/graph/api/user-sendmail?view=graph-rest-1.0&tabs=http); [Send Outlook messages in MIME format](https://learn.microsoft.com/en-us/graph/outlook-send-mime-message) |
| Microsoft Graph | the error envelope and its codes | [Microsoft Graph error responses](https://learn.microsoft.com/en-us/graph/errors) |
| Gmail | `users.messages.send` of `me` and of a user by address, its upload URI, and the `Message` it answers with, its `id` and `threadId`; a message added to a thread by its `threadId`, `In-Reply-To`, `References` and `Subject` | [users.messages.send](https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/send); [Message](https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages) |
| Gmail | the simple upload, `uploadType=media`, the message as `message/rfc822`; the multipart upload, `uploadType=multipart`, a `multipart/related` body of the JSON metadata and then the message; the sending guide's message | [Upload attachments](https://developers.google.com/workspace/gmail/api/guides/uploads); [Create and send email messages](https://developers.google.com/workspace/gmail/api/guides/sending) |
| Gmail | the upload's `maxSize`, 36,700,160 bytes, and the scopes it takes | [Gmail's discovery document](https://gmail.googleapis.com/$discovery/rest?version=v1) |
| Gmail | the statuses, the error envelope and its reasons: `badRequest`, `authError`, `dailyLimitExceeded`, `domainPolicy`, `rateLimitExceeded`, `userRateLimitExceeded`, `backendError`, and the mail sending limit's `429` | [Resolve errors](https://developers.google.com/workspace/gmail/api/guides/handle-errors) |
| Amazon SES | `SendEmail` of API version 2, `Content.Raw.Data`, `Destination`, `EmailTags`, `ConfigurationOverrides` | [SendEmail](https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_SendEmail.html); [MessageTag](https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_MessageTag.html) |
| Amazon SES | the errors of `SendEmail` and those common to every action | [SendEmail](https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_SendEmail.html); [Common errors](https://docs.aws.amazon.com/ses/latest/APIReference-V2/CommonErrors.html) |
| Amazon SES | 50 recipients, and 40 MB of a message once in base64 | [Service quotas](https://docs.aws.amazon.com/ses/latest/dg/quotas.html) |
