//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: each vendor's limits, the
//! bounds of what is read of an answer, and the names of each closed set,
//! so that no implementation posts what another cuts, keeps what another
//! drops, or names a thing another does not.

use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value as Json, json};

use crate::{
    Act, ArchiveAfter, Cloud, DISCORD_API, MARKING, MASTODON_URL_LENGTH, MOST_ANSWER_BYTES,
    MOST_ANSWER_PARTS, MOST_BUTTON_ID_CHARS, MOST_BUTTON_LABEL_CHARS, MOST_BUTTON_VALUE_CHARS,
    MOST_BUTTONS, MOST_CHOICE_CHARS, MOST_CHOICES, MOST_CODE, MOST_COMMAND_DESCRIPTION_CHARS,
    MOST_COMMAND_NAME_CHARS, MOST_COMMANDS, MOST_CONFIRM_LABEL_CHARS, MOST_CONFIRM_TEXT_CHARS,
    MOST_CONFIRM_TITLE_CHARS, MOST_DELIVERY_BYTES, MOST_DISCORD_ALLOWED_MENTIONS,
    MOST_DISCORD_BUTTON_ID_CHARS, MOST_DISCORD_BUTTON_URL_CHARS, MOST_DISCORD_CONTENT_CHARS,
    MOST_DISCORD_DESCRIPTION_CHARS, MOST_DISCORD_EMBED_CHARS, MOST_DISCORD_NONCE_CHARS,
    MOST_DISCORD_THREAD_NAME_CHARS, MOST_DISCORD_TITLE_CHARS, MOST_ID_BYTES, MOST_JOINED_BYTES,
    MOST_MARKER_BYTES, MOST_MARKING_BYTES, MOST_MASTODON_STATUS, MOST_MASTODON_TITLE,
    MOST_MATRIX_CONTENT_BYTES, MOST_MATRIX_TITLE_BYTES, MOST_MENTION_NAME_CHARS, MOST_MENTIONS,
    MOST_NEEDED_BYTES, MOST_NOTICE_TITLE_BYTES, MOST_NTFY_MESSAGE_BYTES, MOST_NTFY_TOPIC_BYTES,
    MOST_OPTIONS, MOST_PAGE_BYTES, MOST_PARTS, MOST_PLACE_BYTES, MOST_PREFIX_BYTES,
    MOST_ROLE_NAME_CHARS, MOST_ROLES_BYTES, MOST_SCOPES_BYTES, MOST_SLACK_BLOCKS,
    MOST_SLACK_BUTTON_URL_CHARS, MOST_SLACK_SECTION_CHARS, MOST_SLACK_TITLE_CHARS, MOST_SYNC_BYTES,
    MOST_SYNC_WAIT_MS, MOST_TEAMS_BOT_BYTES, MOST_TEAMS_BYTES, MOST_TEAMS_TITLE_BYTES, Noting,
    PAGE_EVENTS, PAGE_MESSAGES, PAGE_PINS, PAGE_STATUSES, Permission, SLACK_API, SLACK_HOOKS,
    SYNC_MESSAGES, Style, TEAMS_CHANNEL, Takes,
};

#[test]
fn the_tables_are_the_constants() {
    // A set whose members carry a number is written as each name's number.
    let archive_after: Map<String, Json> = ArchiveAfter::ALL
        .iter()
        .map(|after| (after.name().to_owned(), json!(after.minutes())))
        .collect();
    let permissions: Map<String, Json> = Permission::ALL
        .iter()
        .map(|permission| (permission.name().to_owned(), json!(permission.bit())))
        .collect();
    // The tables are more than one `json!` reads at once, so they are
    // written in two halves, in the order of their names.
    let mut tables = json!({
        "ACTS": Act::ALL.map(Act::name),
        "ARCHIVE_AFTER_MINUTES": archive_after,
        "BUTTON_STYLES": Style::ALL.map(Style::name),
        "CLOUDS": Cloud::ALL.map(Cloud::name),
        "DISCORD_API": DISCORD_API,
        "MARKING": MARKING,
        "MASTODON_URL_LENGTH": MASTODON_URL_LENGTH,
        "MOST_ANSWER_BYTES": MOST_ANSWER_BYTES,
        "MOST_ANSWER_PARTS": MOST_ANSWER_PARTS,
        "MOST_BUTTONS": MOST_BUTTONS,
        "MOST_BUTTON_ID_CHARS": MOST_BUTTON_ID_CHARS,
        "MOST_BUTTON_LABEL_CHARS": MOST_BUTTON_LABEL_CHARS,
        "MOST_BUTTON_VALUE_CHARS": MOST_BUTTON_VALUE_CHARS,
        "MOST_CHOICES": MOST_CHOICES,
        "MOST_CHOICE_CHARS": MOST_CHOICE_CHARS,
        "MOST_CODE": MOST_CODE,
        "MOST_COMMANDS": MOST_COMMANDS,
        "MOST_COMMAND_DESCRIPTION_CHARS": MOST_COMMAND_DESCRIPTION_CHARS,
        "MOST_COMMAND_NAME_CHARS": MOST_COMMAND_NAME_CHARS,
        "MOST_DELIVERY_BYTES": MOST_DELIVERY_BYTES,
        "MOST_DISCORD_ALLOWED_MENTIONS": MOST_DISCORD_ALLOWED_MENTIONS,
        "MOST_DISCORD_BUTTON_ID_CHARS": MOST_DISCORD_BUTTON_ID_CHARS,
        "MOST_DISCORD_BUTTON_URL_CHARS": MOST_DISCORD_BUTTON_URL_CHARS,
        "MOST_DISCORD_CONTENT_CHARS": MOST_DISCORD_CONTENT_CHARS,
        "MOST_DISCORD_DESCRIPTION_CHARS": MOST_DISCORD_DESCRIPTION_CHARS,
        "MOST_DISCORD_EMBED_CHARS": MOST_DISCORD_EMBED_CHARS,
        "MOST_DISCORD_NONCE_CHARS": MOST_DISCORD_NONCE_CHARS,
        "MOST_DISCORD_THREAD_NAME_CHARS": MOST_DISCORD_THREAD_NAME_CHARS,
        "MOST_DISCORD_TITLE_CHARS": MOST_DISCORD_TITLE_CHARS,
        "MOST_ID_BYTES": MOST_ID_BYTES,
        "MOST_MARKER_BYTES": MOST_MARKER_BYTES,
        "MOST_MARKING_BYTES": MOST_MARKING_BYTES,
        "MOST_MASTODON_STATUS": MOST_MASTODON_STATUS,
        "MOST_MASTODON_TITLE": MOST_MASTODON_TITLE,
    });
    let rest = json!({
        "MOST_MATRIX_CONTENT_BYTES": MOST_MATRIX_CONTENT_BYTES,
        "MOST_MATRIX_TITLE_BYTES": MOST_MATRIX_TITLE_BYTES,
        "MOST_MENTIONS": MOST_MENTIONS,
        "MOST_MENTION_NAME_CHARS": MOST_MENTION_NAME_CHARS,
        "MOST_NEEDED_BYTES": MOST_NEEDED_BYTES,
        "MOST_NOTICE_TITLE_BYTES": MOST_NOTICE_TITLE_BYTES,
        "MOST_NTFY_MESSAGE_BYTES": MOST_NTFY_MESSAGE_BYTES,
        "MOST_NTFY_TOPIC_BYTES": MOST_NTFY_TOPIC_BYTES,
        "MOST_OPTIONS": MOST_OPTIONS,
        "MOST_PAGE_BYTES": MOST_PAGE_BYTES,
        "MOST_PARTS": MOST_PARTS,
        "MOST_PLACE_BYTES": MOST_PLACE_BYTES,
        "MOST_PREFIX_BYTES": MOST_PREFIX_BYTES,
        "MOST_ROLES_BYTES": MOST_ROLES_BYTES,
        "MOST_ROLE_NAME_CHARS": MOST_ROLE_NAME_CHARS,
        "MOST_SCOPES_BYTES": MOST_SCOPES_BYTES,
        "MOST_SLACK_BLOCKS": MOST_SLACK_BLOCKS,
        "MOST_SLACK_SECTION_CHARS": MOST_SLACK_SECTION_CHARS,
        "MOST_SLACK_TITLE_CHARS": MOST_SLACK_TITLE_CHARS,
        "MOST_SYNC_BYTES": MOST_SYNC_BYTES,
        "MOST_SYNC_WAIT_MS": MOST_SYNC_WAIT_MS,
        "MOST_TEAMS_BOT_BYTES": MOST_TEAMS_BOT_BYTES,
        "MOST_TEAMS_BYTES": MOST_TEAMS_BYTES,
        "MOST_TEAMS_TITLE_BYTES": MOST_TEAMS_TITLE_BYTES,
        "NOTINGS": Noting::ALL.map(Noting::name),
        "OPTION_TYPES": Takes::ALL.map(Takes::name),
        "PAGE_MESSAGES": PAGE_MESSAGES,
        "PAGE_PINS": PAGE_PINS,
        "PAGE_STATUSES": PAGE_STATUSES,
        "PERMISSION_BITS": permissions,
        "SLACK_API": SLACK_API,
        "SLACK_HOOKS": SLACK_HOOKS,
        "SYNC_MESSAGES": SYNC_MESSAGES,
        "TEAMS_CHANNEL": TEAMS_CHANNEL,
    });
    if let (Some(tables), Json::Object(rest)) = (tables.as_object_mut(), rest) {
        tables.extend(rest);
        // The halves are each as long as one `json!` reads.
        tables.insert("PAGE_EVENTS".to_owned(), json!(PAGE_EVENTS));
        tables.insert("MOST_JOINED_BYTES".to_owned(), json!(MOST_JOINED_BYTES));
        for (name, most) in [
            ("MOST_CONFIRM_LABEL_CHARS", MOST_CONFIRM_LABEL_CHARS),
            ("MOST_CONFIRM_TEXT_CHARS", MOST_CONFIRM_TEXT_CHARS),
            ("MOST_CONFIRM_TITLE_CHARS", MOST_CONFIRM_TITLE_CHARS),
        ] {
            tables.insert(name.to_owned(), json!(most));
        }
        tables.insert(
            "MOST_SLACK_BUTTON_URL_CHARS".to_owned(),
            json!(MOST_SLACK_BUTTON_URL_CHARS),
        );
    }
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&tables)
        .unwrap();
}
