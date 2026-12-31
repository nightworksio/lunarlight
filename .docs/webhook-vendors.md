---
section: reference
---

# Webhook vendors

How each vendor proves that a delivery is its own, as
`crates/lunarlight-webhook/src/vendors.rs` has it. Every row follows the
vendor's documentation, read on 2026-12-04, 2026-12-06 and 2026-12-13. A
vector is **published** where the vendor prints the key, the body and the
signature, and **made here** where the key and the body are invented and
signed by another implementation than the one under test.

## Vendors that sign the body

| Vendor | Name | Scheme | Vectors |
|--------|------|--------|---------|
| [Standard Webhooks](https://github.com/standard-webhooks/standard-webhooks/blob/main/spec/standard-webhooks.md) | `standard_webhooks` | `webhook-signature`: `v1,` and base64 HMAC-SHA256 of `id.time.body`, five minutes | [published](https://github.com/standard-webhooks/standard-webhooks/blob/main/libraries/go/webhook_test.go), made here |
| [Standard Webhooks, asymmetric](https://github.com/standard-webhooks/standard-webhooks/blob/main/spec/standard-webhooks.md) | `standard_webhooks_asymmetric` | `v2a,` and base64 Ed25519 of the SHA-256 of `endpoint.id.time.body` | published, in the specification |
| [GitHub](https://docs.github.com/en/webhooks/using-webhooks/validating-webhook-deliveries) | `github` | `X-Hub-Signature-256`: `sha256=` and hex HMAC-SHA256 of the body | published, made here |
| [Forgejo](https://forgejo.org/docs/latest/user/webhooks/) and [Gitea](https://docs.gitea.com/usage/webhooks) | `forgejo_gitea` | `X-Forgejo-Signature`, or `X-Gitea-Signature` where that is not there: hex HMAC-SHA256 of the body. Forgejo sends both, as its [source](https://codeberg.org/forgejo/forgejo/src/branch/forgejo/services/webhook/shared/payloader.go) shows; Gitea sends its own | made here |
| [GitLab, signing token](https://docs.gitlab.com/user/project/integrations/webhooks/) | `gitlab` | Standard Webhooks | made here |
| [Stripe](https://docs.stripe.com/webhooks) | `stripe` | `Stripe-Signature`: `t=`, `v1=` hex HMAC-SHA256 of `time.body`, five minutes | made here |
| [Slack](https://docs.slack.dev/authentication/verifying-requests-from-slack/) | `slack` | `X-Slack-Signature`: `v0=` and hex HMAC-SHA256 of `v0:time:body`, five minutes | published, made here |
| [Discord](https://docs.discord.com/developers/interactions/overview) | `discord` | `X-Signature-Ed25519`: hex Ed25519 of the time and the body. Discord names no tolerance; five minutes is ours | made here |
| [Shopify](https://shopify.dev/docs/apps/build/webhooks/subscribe/https) | `shopify` | `X-Shopify-Hmac-SHA256`: base64 HMAC-SHA256 of the body | made here |
| [WooCommerce](https://woocommerce.github.io/woocommerce-rest-api-docs/) | `woocommerce` | `X-WC-Webhook-Signature`: base64 HMAC-SHA256 of the body | made here |
| [Mollie](https://docs.mollie.com/reference/webhooks-new) | `mollie` | `X-Mollie-Signature`, which may come twice: `sha256=` and hex HMAC-SHA256 of the body | made here |
| [Mailchimp](https://mailchimp.com/developer/marketing/guides/sync-audience-data-webhooks/) | `mailchimp` | `X-Mailchimp-Signature`: as Stripe, for a webhook made with a signing secret | made here |
| [Calendly](https://developer.calendly.com/api-docs/overview/webhooks/webhook-signatures) | `calendly` | `Calendly-Webhook-Signature`: as Stripe, three minutes | made here |
| [Meta](https://developers.facebook.com/docs/graph-api/webhooks/getting-started) | `meta` | As GitHub, with the app secret | made here |
| [Twilio](https://www.twilio.com/docs/usage/security) | `twilio` | `X-Twilio-Signature`: base64 HMAC of the URL and the sorted form fields, SHA-1 unless a [shared key](https://www.twilio.com/docs/usage/webhooks/webhook-shared-keys) says SHA-256 | made here |
| [HubSpot, v3](https://developers.hubspot.com/docs/apps/developer-platform/build-apps/authentication/request-validation) | `hubspot` | `X-HubSpot-Signature-V3`: base64 HMAC-SHA256 of method, URL, body and time, five minutes | made here |
| [LinkedIn](https://learn.microsoft.com/en-us/linkedin/shared/api-guide/webhook-validation) | `linkedin` | `X-LI-Signature`: hex HMAC-SHA256 of `hmacsha256=` and the body | made here |
| [Typeform](https://www.typeform.com/developers/webhooks/secure-your-webhooks/) | `typeform` | `Typeform-Signature`: `sha256=` and base64 HMAC-SHA256 of the body | made here |
| [Tally](https://tally.so/help/webhooks) | `tally` | `Tally-Signature`: base64 HMAC-SHA256 of the body | made here |
| [Leat](https://docs.leat.com/v3/oauth/webhooks.md) | `leat` | `Signature`: hex HMAC-SHA256 of the body | made here |
| [Trengo](https://developers.trengo.com/docs/verifiying-request) | `trengo` | `Trengo-Signature`: the time, `;`, and hex HMAC-SHA256 of `time.body`. Trengo names no tolerance; five minutes is ours | made here |
| [Booking Experts](https://developers.bookingexperts.com/docs/security-and-data-protection) | `booking_experts` | `X-BE-Signature`: as GitHub, with the app's client secret, on webhooks and commands alike | made here |
| [Plug&Pay](https://docs.plugandpay.nl/docs/plug-pay/38jm8ez0c40hl-create-a-new-rule#webhook-security) | `plug_and_pay` | `X-Signature`: hex HMAC-SHA256 of the body, for a rule that was given a webhook key | made here |
| [WebinarGeek](https://help.webinargeek.com/en/articles/8890733-webhooks) | `webinargeek` | `Signature`: `sha256=` and hex HMAC-SHA256 of the body. The `ID` header beside it is not signed | published, made here |
| [Resos](https://resos.com/openapi.yaml) | `resos` | `Resos-Signature`: as Stripe. The `Resos-Event-Id` header is not signed. Resos documents its webhooks as not yet sent | made here |
| [Zapier, connection webhooks](https://docs.zapier.com/white-label/connection-webhooks/verify-signatures) | `zapier` | Standard Webhooks | made here |

## Ed25519 in each language

Discord and asymmetric Standard Webhooks sign with Ed25519. The Rust crate
accepts a signature whose equation holds up to a point of small order, as the
specification allows; the TypeScript package checks it with WebCrypto, which
asks the equation exactly. They differ only for a signature whose `R`, or a
key, has a part of small order added to it, which no honest signer makes, and
no vector holds one.

## Vendors that send a token and sign nothing

Whoever has seen one of these deliveries can write the next, so the answer says
`presented` and not `signed`. Ask the vendor what happened before acting on it.

| Vendor | Name | Scheme | Vectors |
|--------|------|--------|---------|
| [GitLab, secret token](https://docs.gitlab.com/user/project/integrations/webhooks/) | `gitlab_token` | `X-Gitlab-Token` is the token | made here |
| [Google Ads lead forms](https://developers.google.com/google-ads/webhook/docs/implementation) | `google_ads` | `google_key` in the body is the form's key | made here |
| [Weeztix](https://docs.weeztix.com/docs/webhooks/remarks) | `weeztix` | `OpenTicket-Identifier` is the webhook's nonce | made here |
| [Matrix, application services](https://spec.matrix.org/v1.19/application-service-api/#authorization) | `matrix_appservice` | `Authorization`: `Bearer` in any case, a space and the registration's `hs_token`. The `access_token` query parameter of the specification before 1.4 is not read | made here |
| [Pipedrive](https://pipedrive.readme.io/docs/guide-for-webhooks-v2) | `pipedrive` | HTTP Basic, its scheme in any case, with the user name and password the webhook was made with | made here |
| [Google Pub/Sub push](https://docs.cloud.google.com/pubsub/docs/authenticate-push-subscriptions) | `openid` | A token signed by Google (RS256) names the sender. It covers nothing of the body. A key has a modulus of 2048 to 8192 bits and an exponent of at most 2^33 - 1, both counted without leading zero bytes. `exp` and `iat` are whole numbers of seconds, judged by their value, of at most 2^53 - 1 either way | made here |

## Vendors with no row

| Vendor | Why |
|--------|-----|
| [Mollie, classic](https://docs.mollie.com/reference/webhooks) | Sends an id and signs nothing. Read the payment back. |
| [Smoobu](https://docs.smoobu.com/) | Signs the calls made to its API. Its documentation names no signature on a webhook. |
| [Eventbrite](https://www.eventbrite.com/platform/api) | Its API reference names no signature. |
| [Beds24](https://wiki.beds24.com/index.php/Category:API_V2) | Its API pages name no signature. |
| [vPlan](https://docs.api.vplan.com/webhook-697086f0.md) | Makes a signing secret, and does not say how a delivery is signed with it. |
| [ActiveCampaign](https://developers.activecampaign.com/docs/webhooks) | An HMAC-SHA256 of the body, in a header the customer names. The encoding is not documented. |
| [Stager](https://stager.stager.co/public/api/feed/feed-spec-v1.yaml) | `X-Signature` is an HMAC-SHA256 of the body. The encoding is not documented. |

A vendor without a row that signs its body is verified with `Scheme::body`,
once a real delivery has shown its encoding.
