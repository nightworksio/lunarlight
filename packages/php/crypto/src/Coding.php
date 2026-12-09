<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/**
 * The bounds of RFC 8188's `aes128gcm` content coding, and of Web Push's messages in it (RFC 8291),
 * as the Rust crate names them. Every implementation of the coding writes and reads within them,
 * so they are here, beside the keys, and not in one implementation.
 */
final class Coding
{
    /** The bytes of the salt a coded body starts with (RFC 8188, section 2.1). */
    public const int SALT_LENGTH = 16;

    /** The least record size RFC 8188 allows: one byte of content, the delimiter and the tag. */
    public const int FEWEST_RECORD_BYTES = 18;

    /**
     * The record size a push message's header names. RFC 8291 asks for one record larger than the
     * message, and this is the size its example names.
     */
    public const int PUSH_RECORD_SIZE = 4096;

    /**
     * The most bytes a push message and its padding may have together: what fits in the 4096 bytes
     * of a body every push service takes, after the header of 86 bytes, the delimiter and the tag
     * (RFC 8291, section 4).
     */
    public const int MOST_PUSH_BYTES = 3993;
}
