//! The deepest source each language's reader takes, and a long row of what
//! does not nest, read on the stack a wasm module has.
//!
//! What a source may weigh is set by measurement, and a release of a parser
//! may take more stack for each level. Past the end of its stack a process
//! ends, so a reader that takes more than the megabyte a wasm module has
//! ends this test. That is asked of an optimised build, which is what a
//! module is: `cargo test --release -p lunarlight-facts --test stack`. The
//! frames of any other build are several times as large, and get a stack that
//! is as many times larger.

use lunarlight_facts::script::{self, Dialect};
use lunarlight_facts::{ErrorKind, Facts, blade, php, rust};

/// The stack each source is read on, in bytes.
const STACK: usize = if cfg!(debug_assertions) {
    16 * 1024 * 1024
} else {
    1024 * 1024
};
/// How often something is repeated to be deeper than any reader takes.
const TOO_OFTEN: usize = 5_000;
/// How often what may go on for ever is repeated.
const ROW: usize = 20_000;
/// How often anything here may at least be repeated inside itself.
const LEAST: usize = 8;

type Read = fn(&str) -> Facts;

/// `pattern` with what is between each `‹` and its `›` repeated.
fn repeated(pattern: &str, often: usize) -> String {
    let mut source = String::new();
    for (place, part) in pattern.split(['‹', '›']).enumerate() {
        let times = if place % 2 == 1 { often } else { 1 };
        source.extend(std::iter::repeat_n(part, times));
    }
    source
}

/// Whether `facts` were read whole, and not cut where they nest too deep.
fn whole(facts: &Facts) -> bool {
    let mut errors = facts.errors.iter();
    !errors.any(|error| error.unread() == ErrorKind::NestingTooDeep)
}

/// Reads each of `patterns` as deep as `read` takes it, and one level deeper.
fn nests(read: Read, patterns: &[&str]) {
    for pattern in patterns {
        let (mut taken, mut refused) = (1_usize, TOO_OFTEN);
        assert!(!whole(&read(&repeated(pattern, refused))), "{pattern}");
        while refused - taken > 1 {
            let often = taken.midpoint(refused);
            if whole(&read(&repeated(pattern, often))) {
                taken = often;
            } else {
                refused = often;
            }
        }
        assert!(taken >= LEAST, "{pattern} is taken {taken} deep");
    }
}

/// Reads a long row of each of `patterns`.
fn goes_on(read: Read, patterns: &[&str]) {
    for pattern in patterns {
        assert_eq!(read(&repeated(pattern, ROW)).errors, [], "{pattern}");
    }
}

/// Runs `test` on a stack of [`STACK`].
fn on_the_stack(test: fn()) {
    let thread = std::thread::Builder::new().stack_size(STACK).spawn(test);
    assert!(thread.is_ok_and(|running| running.join().is_ok()));
}

#[test]
fn php_is_read_within_the_stack() {
    on_the_stack(|| {
        nests(
            php::read,
            &[
                "<?php ‹(›1‹)›;",
                "<?php ‹[›1‹]›;",
                "<?php ‹f(›1‹)›;",
                "<?php ‹{› f(); ‹}›",
                "<?php ‹(int) ›$a;",
                "<?php ‹@›$a;",
                "<?php ‹! @›$a;",
                "<?php ‹clone ›$a;",
                "<?php ‹$a = ›1;",
                "<?php ‹1 ** ›1;",
                "<?php ‹$a ? 1 : $b = ›1;",
                "<?php ‹$a ? (›1‹) : 2›;",
                "<?php ‹fn() => ›1;",
                "<?php ‹function() { return ›1‹; }›;",
                "<?php ‹new class { function f() { return ›1‹; } }›;",
                "<?php ‹match(1) { 1 => ›1‹ }›;",
                "<?php ‹throw ›$a;",
                "<?php function f() { ‹yield ›1; }",
                "<?php ‹if (1) ›f();",
                "<?php if (1) {} ‹else if (1) {} ›",
                "<?php ‹if (1): ›f();‹ endif;›",
                "<?php ‹try ›f();",
                "<?php ‹switch (1) case 1: ›f();",
                "<?php ‹$a = function b() ›1;",
                "<?php ‹switch (f(function () { ›f();‹ })) {} ›",
                "<?php ‹function b($c $d) {} ›",
                "<?php if (1): ‹if (1) $a; else ›f(); endif;",
                "<?php ‹while (1) { ›f();‹ }›",
                "<?php ‹class A { use B function f() { try { ›f();",
                "<?php class A { use B public $a { get => ‹match ›1;",
                "<?php ‹? ›1;",
                "<?php ‹isset ›1;",
                "<?php ‹for ; ›1;",
                "<?php ‹] A::try ›1;",
                "<?php ‹case A::try ›1;",
                "<?php ] match (1) { ‹, A::try ›1;",
                // Each of these is three levels to the parser and one here.
                "<?php ‹$a ~ function ›1;",
                "<?php match ‹~ function f ›1;",
                "<?php ‹= int set ~ function ›1;",
                "<?php ‹! static function f() {} ›1;",
                "<?php ‹function :: abstract ! ›1;",
                "<?php else : ‹$b 1 ! function ›1;",
                "<?php if try) ‹$a match (1) { function f() {} ›1;",
                "<?php ‹\"{$a[›1‹]}\"›;",
                "<?php ‹\"{$a[(fn() => ›1‹)()]}\"›;",
                "<?php $a = ‹[1 => 'a' . ($b ?? ›1‹)]›;",
            ],
        );
        goes_on(
            php::read,
            &[
                "<?php ‹f(); ›",
                "<?php $a = ‹'x' . ›'x';",
                "<?php $a = ‹$b ?: ›'x';",
                "<?php $a‹->b('x')›;",
                "<?php $a‹['x']›;",
                "<?php ‹!›$a;",
                "<?php ‹if (1): if (1) $a; ?> <?php elseif (1): $b; endif; ›",
                "<?php ‹switch ((int) $a) {} ›",
                "<?php $a = [‹1, ›];",
                "<?php $a = \"‹{$b} ›\";",
            ],
        );
    });
}

#[test]
fn blade_is_read_within_the_stack() {
    on_the_stack(|| {
        nests(
            blade::read,
            &[
                "{{ ‹(›1‹)› }}",
                "{{ ‹fn() => ›1 }}",
                "@if(‹(›1‹)›) a @endif",
            ],
        );
        goes_on(
            blade::read,
            &["‹<a>›", "‹@if(1) ›", "‹{{ $a }} ›", "‹<x-a :b=\"1\"> ›"],
        );
    });
}

#[test]
fn rust_is_read_within_the_stack() {
    on_the_stack(|| {
        nests(
            rust::read,
            &[
                "fn f() { ‹(›a‹)› }",
                "fn f() { ‹[›a‹]›; }",
                "fn f() { ‹{ ›a‹ }› }",
                "fn f() { ‹a(›b‹)›; }",
                "fn f() { ‹!›a }",
                "fn f() { ‹return ›a }",
                "fn f() { ‹a = ›b }",
                "fn f() { ‹|a| ›b }",
                "fn f() { a‹.b()› }",
                "fn f() { a‹ + b› }",
                "fn f() { ‹if a {} else ›{} }",
                "fn f() { ‹match a { b => ›c‹ }› }",
                "fn f(a: ‹&›B) {}",
                "type A = ‹B<›C‹>›;",
                "‹mod a { ›fn f() {}‹ }›",
            ],
        );
        goes_on(
            rust::read,
            &[
                "‹fn f() {} ›",
                "fn f() { ‹a(); › }",
                "const A: B = [‹1, ›];",
            ],
        );
    });
}

#[test]
fn typescript_is_read_within_the_stack() {
    on_the_stack(|| {
        nests(
            |source| script::read(source, Dialect::Tsx),
            &[
                "‹(›a‹)›",
                "a = ‹[›a‹]›",
                "a = ‹{a: ›a‹}›",
                "‹{›a‹}›",
                "‹a(›a‹)›",
                "a = ‹`${›a‹}`›",
                "‹!›a",
                "‹a => ›a",
                "‹a => { ›a‹ }›",
                "‹a = ›a",
                "‹a ? b : ›a",
                "‹if (a) ›b",
                "‹function a() { ›b‹ }›",
                "a = ‹class { b() { ›c‹ } }›",
                "let a: ‹A<›b‹>›",
                "let a: ‹() => ›b",
                "a = ‹<a>›b‹</a>›",
                "a = ‹<a b={›c‹} />›",
            ],
        );
        goes_on(
            |source| script::read(source, Dialect::Tsx),
            &[
                "‹a(); ›",
                "a‹.b()›",
                "a‹ + b›",
                "a‹ && b›",
                "a = [‹1, ›]",
                "a = `‹${b}›`",
                "a = <a>‹<b>{c}</b>›</a>",
                "‹if (a) { b } else { c } ›",
            ],
        );
    });
}

#[test]
fn vue_is_read_within_the_stack() {
    on_the_stack(|| {
        nests(
            |source| script::read(source, Dialect::Vue),
            &[
                "<script>\n‹(›a‹)›\n</script>",
                "<template>{{ ‹(›a‹)› }}</template>",
                "<template><a :b=\"‹[›c‹]›\" /></template>",
            ],
        );
        goes_on(
            |source| script::read(source, Dialect::Vue),
            &[
                "<template>‹<a>›‹</a>›</template>",
                "<template>‹{{ a }} ›</template>",
            ],
        );
    });
}
