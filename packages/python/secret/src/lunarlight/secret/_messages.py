"""What this package says to a person, each message a function of its arguments that answers its
English, a private argument in it too.

Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
hand: a test fails where the two differ.
"""

# fmt: off
# ruff: noqa: E501, RUF100


def misdirected_hostless() -> str:
    """A secret can be bound to hosts, the only ones it may be sent to."""
    return "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds"


def misdirected_unlisted(host: str) -> str:
    """The host is where the request was to go."""
    return f"a secret bound to hosts goes to no other, and {host} is not one of them"


def misdirected_plain(host: str) -> str:
    """The host is where the request was to go, unencrypted."""
    return f"a secret bound to hosts goes over https alone, and the request to {host} is plain http"


def misdirected_named(refusal: str, name: str) -> str:
    """The refusal is one of the messages above, for a secret that has a name."""
    return f"{refusal}, in the secret {name}"
