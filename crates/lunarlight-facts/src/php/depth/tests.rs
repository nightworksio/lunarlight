//! What each part of a source opens, and what it leaves open.

use php_lexer::Lexer;

use super::strings::fits;
use super::*;

/// The most that is open at once in `source`, which is PHP from its start.
fn heaviest(source: &str) -> usize {
    let (most, _) = weighed(source, Depth::new(source).left);
    most
}

/// The most that is open at once in `source`, and how many bytes the parser
/// was asked to read, where those that are `left` are the most it may be.
fn weighed(source: &str, left: usize) -> (usize, usize) {
    let mut depth = Depth::within(source, 0, left);
    let mut lexer = Lexer::new_at(source, 0);
    let mut most = 0;
    loop {
        let token = lexer.next_token();
        let bytes = token.span.start as usize..token.span.end as usize;
        assert!(depth.take(token.kind, bytes), "{source}");
        most = most.max(depth.weight());
        if token.kind == TokenKind::Eof {
            return (most, left.saturating_sub(depth.left));
        }
    }
}

/// How much one more `part` adds to a row of them.
fn added(part: &str) -> usize {
    let (ten, twenty) = (heaviest(&part.repeat(10)), heaviest(&part.repeat(20)));
    let ten = twenty.checked_sub(ten).unwrap();
    assert_eq!(ten % 10, 0, "{part}");
    ten / 10
}

/// Whether a longer row of `part` after `before` weighs more.
fn grows(before: &str, part: &str) -> bool {
    let row = |often| heaviest(&format!("{before}{}", part.repeat(often)));
    row(20).saturating_sub(row(10)) >= 10
}

#[test]
fn what_is_inside_the_one_before_it_adds_up() {
    for (part, each) in [
        ("(", 1),
        ("[", 1),
        ("{", 1),
        ("f(", 1),
        ("#[A(", 2),
        ("$a->{", 1),
        ("${", 2),
        ("match(1) { 1 => ", 1),
        ("new class { function f() {", 4),
        ("fn() => ", 1),
        ("fn($a): ?int => ", 1),
        ("static fn() => ", 1),
        ("#[A] fn() => ", 1),
        ("function() {", 2),
        ("if (1) ", 1),
        ("while (1) ", 1),
        ("for (;;) ", 1),
        ("foreach ($a as $b) ", 1),
        ("declare(a=1) ", 1),
        ("do ", 1),
        ("else if (1) {} ", 1),
        ("if (1) $a; else ", 1),
        ("if (1) {} elseif (1) ", 1),
        ("if (1) if (1) $a; else $a; else ", 1),
        ("if (1) if (1) $a; else $a; elseif (1) ", 1),
        ("if (1): ", 2),
        ("while (1): ", 2),
        ("for (;;): ", 2),
        ("foreach ($a as $b): ", 2),
        ("switch (1): case 1: ", 2),
        ("declare(a=1): ", 2),
        ("if (1): $a; else if (1): ", 4),
        ("$a = ", 1),
        ("$a .= ", 1),
        ("-$a = ", 2),
        ("$a = $b++ . ", 2),
        ("$a = $b->{'c'}++ . ", 2),
        ("$a = ${'c'}++ . ", 2),
        ("1 ** ", 1),
        ("1 ?? ", 1),
        ("1 ? ", 1),
        ("1 ? 2 : $a = ", 2),
        ("$a ? function(): T {} : $b = ", 2),
        ("$a ? fn(): T => 1 : $b = ", 2),
        ("$", 1),
        ("@", 1),
        ("! @", 2),
        ("clone ", 1),
        ("new ", 1),
        ("print ", 1),
        ("throw ", 1),
        ("include ", 1),
        ("include_once ", 1),
        ("require ", 1),
        ("require_once ", 1),
        ("yield ", 1),
        ("yield from ", 1),
        ("yield 1 => ", 1),
        ("1 + yield match(1) {} + ", 2),
        ("(int) ", 1),
        ("(ARRAY)", 1),
        ("(void) 1 + ", 2),
    ] {
        assert_eq!(added(part), each, "{part}");
    }
}

#[test]
fn what_is_beside_the_one_before_it_does_not() {
    for (part, most) in [
        ("!", 1),
        ("--", 1),
        ("$a; ", 0),
        ("$a++; ", 0),
        ("?> <?php ", 0),
        ("a: ", 0),
        ("$a++ + ", 1),
        ("$a ?: ", 1),
        ("!$a && !$b && ", 2),
        ("(int) $a . (string) $b . ", 2),
        ("$a ? 1 : 2 ? 3 : 4 . ", 2),
        ("$a instanceof B || ", 2),
        ("$a instanceof static . ", 2),
        ("new A . ", 2),
        ("$$a . ", 2),
        ("!$a[1] . ", 3),
        ("!A\\B() . ", 3),
        ("f(int)", 1),
        ("[int]", 1),
        ("$a->b()", 1),
        ("$a->clone()", 1),
        ("$a->print . ", 1),
        ("A::b . ", 1),
        ("$a->{'b'} . ", 2),
        ("f(!1, -2, $a = 3), ", 2),
        ("f(if: 1, else: 2, for: 3); ", 3),
        ("[1 => !2, 3 => fn() => 4], ", 3),
        ("&$a, ", 1),
        ("yield 1; ", 1),
        ("static $a = 1; ", 1),
        ("case A|B: ", 1),
        ("case -1: ", 1),
        ("if (1) $a; ", 2),
        ("if (1) {} ", 2),
        ("if (1) {} elseif (1) {} else {} ", 2),
        ("while (1) $a; ", 2),
        ("while (1) {} ", 2),
        ("do $a; while (1); ", 2),
        ("do {} while (1); ", 2),
        ("for (;;): endfor; ", 2),
        ("if (1): while (1): $a; endwhile; endif; ", 4),
        (
            "if (1): foreach ($a as $b) {} elseif (1): $c; else: $d; endif; ",
            4,
        ),
        ("if (1): if (1) $a; ?> <?php elseif (1): $b; endif; ", 4),
        ("if (1): if (1) $a; ?> <?php else: $b; endif; ", 4),
        ("switch (1) { case -1: case -2: default: break; } ", 3),
        ("switch (1): case -1: endswitch; ", 3),
        ("foreach ($a as $b): endforeach; ", 2),
        ("declare(a=1): enddeclare; ", 3),
        ("try {} catch (A $a) {} finally {} ", 1),
        ("function f(): A|B { return -1; } ", 4),
        ("$a = function() use ($b): ?A {}; ", 3),
        ("$a = fn(#[A] &$b = [1]) => 2; ", 5),
        ("#[A] #[B(1)] final class A extends B implements C {} ", 2),
    ] {
        assert_eq!(
            (added(part), heaviest(&part.repeat(10))),
            (0, most),
            "{part}"
        );
    }
}

#[test]
fn a_head_that_comes_to_its_brace_leaves_nothing_open() {
    for part in [
        "function f() {} ",
        "function _f($a) {} ",
        "function &f($a, &$b, ...$c): ?A {} ",
        "function match(?int $a, A|\\B\\C|null &$b, \\D ...$c): static|null {} ",
        "function f($a = [1, 'a' => -2, \"b\" => C, ], $b = null,): \\A\\B {} ",
        "function f($a = array(B::C, 'd' => !1 + 2.5), $e = \\F\\g(1, $h)->i[2]) {} ",
        "function f($a = self::B, $c = [[]], $d = array(), &...$e): array {} ",
        "function f($a = B::class, $b = false, $c = parent::D) {} ",
        "function f(self $a, parent|true $b): self|false {} ",
        "function \u{e9}(\u{c9} $a) {} ",
        "$a = function () {}; ",
        "$a = static function &(A $b) use ($c, &$d,): void {}; ",
        "$a = function () use ($b) {}; ",
        "f(function (): ?A { return function () {}; }); ",
        "if (1) function f() {} ",
        "if (1) {} else { function f() {} } ",
        "if (1): function f() {} endif; ",
        "switch (1) { case 1: function f() {} } ",
        "?> a <?php function f() {} ",
        "#[A(1)] function f() {} ",
        "public function f() {} ",
        "final static function f() {} ",
        "switch ($a::$b) {} ",
        "switch ($a = -f()) {} ",
        "switch (f()) { default: } ",
        "switch (1): endswitch; ",
        "$a = match ($b instanceof C || $d?->e(1, 2) === static::F) {}; ",
        "$a = match (true) { 1 => function () {} }; ",
        "try {} catch (\\A\\B|C) {} catch (D $e) {} finally {} ",
        "class A {} ",
        "final readonly class A extends \\B\\C implements D, \\E {} ",
        "#[A] #[B] abstract class C implements D {} ",
        "$a = new class {}; ",
        "$a = new readonly class extends B {}; ",
        "$a = new #[A] class(1, $b, ) extends C implements D {}; ",
        "interface A extends B, C {} ",
        "trait A {} ",
        "enum A {} ",
        "enum A: ?int implements B {} ",
        "enum A: B|C {} ",
        "enum extends B {} ",
        "enum::a(); ",
        "$a = A\\match\\b(); ",
        "use function a\\b; ",
        "#[A(class: B::class)] function f() {} ",
        "#[A(1, class: B::class)] class C {} ",
        "class A { const TRY = 1; abstract function match(): int; function f() {} } ",
        "interface A { function f($a); public function g(A $b = null); } ",
        "class A { public function f() { try {} finally {} function g() {} } } ",
    ] {
        assert_eq!(added(part), 0, "{part}");
    }
}

#[test]
fn a_head_that_holds_more_leaves_nothing_open_either() {
    for part in [
        "switch ((int) $a) {} ",
        "switch (($a)) {} ",
        "switch ((int) $a): endswitch; ",
        "switch ($a ? 1 : 2) { case 1: f(); } ",
        "switch (isset($a[1]) && !empty($b)) {} ",
        "switch (new A(1)) {} ",
        "switch (@$a[0]) {} ",
        "switch ($a++ <=> ~$b) {} ",
        "switch ($a->{'b'}) {} ",
        "switch (${'a'}) {} ",
        "switch (f(...$a)) {} ",
        "switch (f(a: 1)) {} ",
        "switch (`ls`) {} ",
        "switch ((fn(A&B $a) => $a)(1)) {} ",
        "switch (f(function () { return function (A&B $a) { f(); }; }, 1)) { default: g(); } ",
        "switch ((function () { switch ((int) $a) { case 1: try { f(); } finally {} } })()) {} ",
        "switch (match ((int) $a) { 1, 2 => 3, default => 4 }) {} ",
        "switch (new class((int) $a) extends B { function f() { g(); } }) {} ",
        "$a = match ((string) $a) { 1 => function (A&B $b) {} }; ",
        "$a = match (($a)) {}; ",
        "$a = match ($a->case) {}; ",
        "$a = function (A&B $a) {}; ",
        "$a = function ((A&B)|null $a): (A&B)|null {}; ",
        "$a = function (#[A] $a, #[B(1)] int $b = 2) {}; ",
        "$a = function ($a = new B, $b = (1 + 2) * 3, $c = PHP_EOL . __DIR__) {}; ",
        "$a = function ($a = C ? 1 : 2) {}; ",
        "$a = function ($a = 0x1F, $b = <<<'X'\n a\n X) {}; ",
        "$a = function (namespace\\A $a) {}; ",
        "$a = function (Enum $a): Enum {}; ",
        "function f(A&B $a) {} ",
        "function f(#[A] $a): A&B {} ",
        "function f($a /* b */ = /* { */ 1) // {\n {} ",
        "try {} catch (Enum | namespace\\A $a) {} ",
        "$a = new class(new B) {}; ",
        "$a = new class(...$b, a: 1) {}; ",
        "$a = new class(function () { return 1; }) extends B { function f($a = new C) { switch ((int) $a) {} } }; ",
        "class A extends Enum {} ",
        "class A extends Match\\B implements namespace\\C, Switch\\D {} ",
        "interface A extends Trait\\B {} ",
        "enum A: string implements Enum\\B {} ",
        "f(match: 1); ",
        "f(1, match: 2, try: [f(switch: 3)], function: 4); ",
        "$a = $b ? f(function: 1) : 2; ",
        "$a = match (1) { 1 => f(match: 1), 2 => 3 }; ",
        "$a = match (1) { f(match: 1) => 1 }; ",
        "#[A(match: false)] function f() {} ",
        "#[A(1), B([1], try: false)] class C { #[D(match: false)] public $a; #[D(switch: 1)] function f() {} } ",
        "use A\\{function b, const c, function d\\e as f}; ",
        "use Trait\\A; ",
        "new Match\\A; ",
        "class A { use B, C { try as a; switch as private; B::match insteadof C; } } ",
        "class A { function &match() {} function for(): A {} static function switch($a): int { return 1; } } ",
        "interface A { function if(): A; function while(): int; } ",
    ] {
        assert_eq!(added(part), 0, "{part}");
    }
}

#[test]
fn a_name_leaves_nothing_open() {
    for part in [
        "foreach ($a->for as $b) {} ",
        "foreach ($a->if as $b => $c) {} ",
        "for ($a = $b->for; $c < $b->if; $c->while++) {} ",
        "$a = match ($b->for) { 1 => $c->if, default => $c->switch }; ",
        "$a = match ($b->try()) { A::IF, A::FOR => 1 }; ",
        "$a = function ($b = A::FOR) {}; ",
        "$a = function (A&B $b, C\\Function $c) {}; ",
        "$a = fn ($b = A::FOR) => $b->if; ",
        "$a = fn (A\\Function $b) => 1; ",
        "list($a->for) = $b; ",
        "[$a->for, $b->if] = $c; ",
        "$a = new class(A::FOR) { public $b = A::IF; const IF = 1, FOR = A::IF; function f($a = A::IF) {} }; ",
        "switch ($a->if) { case A::FOR: $b->if(); break; case A::IF: case B\\C::SWITCH: default: $c->for; } ",
        "switch ($a->if): case A::FOR: $b->if; default: $c->for(); endswitch; ",
        "switch ($a) { } ",
        "switch ($a) { ; case 1: } ",
        "switch ($a): endswitch; ",
        "if ($a->if): echo $b->for; elseif ($c->while): $d->if; else: $e->for; endif; ",
        "if ($a) $b->if; else $b->for; ",
        "if ($a) {} elseif ($b->for) {} else if ($c->if) {} ",
        "do $a->for; while ($a->if); ",
        "class A { public ?array $b { get => $this->for; set(?array $c) { $this->if = $c; } } } ",
        "class A { public array $b = B::FOR { get { return $this->b + $this->if; } set(array $c) => $this->try; } } ",
        "class A { public ?array $b = null; private static array $c = [], $d; function f(?array $a = null, array|null &...$b): ?array {} } ",
        "abstract class A { abstract function f(array $a): array|null; } ",
        "$a = static fn (?array $b, array $c = []): ?array => $b; ",
        "$a = function (array $b, ?A $c) use ($d): ?array {}; ",
        "namespace A\\For {} ",
        "use A\\For; ",
        "use A\\{For\\B, C\\Switch}; ",
        "$a = \\A\\for(1) + B\\Try::c(); ",
        "function f() { yield $b->if; return $c->for; } ",
        "enum A: int { case If = 1; case For = B::IF; const Switch = 2; const array TRY = []; } ",
        "enum A { case Array; case List; case Empty; } ",
        "class A { use B { f as array; if as for; B::try as switch; } } ",
        "#[A(B::IF, for: 1)] function f(#[C(B::FOR)] $a) {} ",
        "f(array: 1, list: 2, isset: 3, empty: 4, if: 5, switch: 6, do: 7, else: 8); ",
        "$a = (array) $b + (array)$c; ",
        "$a = array(1, array(2), list(, $c) = $d); ",
        "$a->array()->list; A::ARRAY; $a::empty(); ",
        "f(function () { g(); }, match: 1, if: $a->for); ",
        "$a->b(function () { return 1; })->for($b)->try()->if; ",
        "$a = match ($b) { 1 => match ($c) { 2 => 3 }, A::Function, 4 => match ($d) { A::Function => 5 } }; ",
        "?> a <?php if ($a): ?> b <?php endif ?> c <?php ",
        "while ($a->valid): $b->if; endwhile; ",
        "f(...); ",
        "$a = $b ? function (?A $c) {} : fn (): ?A => null; ",
        "catchall: goto catchall; ",
        "do if ($a) f(); else if ($b) g(); while ($c); function f() {} ",
        "if ($a) do while ($b) f(); while ($c); else do {} while ($d); ",
        "foreach ([A::class, $b->enum] as $c) { f(A::class instanceof B); } ",
        "class A extends B\\Enum implements C\\Trait {} ",
    ] {
        assert_eq!(added(part), 0, "{part}");
    }
}

#[test]
fn a_word_counts_where_what_is_before_it_is_wrong() {
    // The parser goes deeper with each of these.
    for (before, part) in [
        ("", "isset "),
        ("", "empty "),
        ("", "array "),
        ("", "eval "),
        ("", "list "),
        ("", "( isset ) "),
        ("", "? "),
        ("", "$a = ? f "),
        ("", "for ; "),
        ("", "for : } "),
        ("", "if : } "),
        ("", "} while function "),
        ("", "foreach function } "),
        ("", "if ( a : 1 ) ) "),
        ("", "fn ( ) "),
        ("", "static fn ( ) : A "),
        ("", "$ function : "),
        ("", "] A :: try "),
        ("", "] A -> function , "),
        ("", "] \\ try "),
        ("", "; elseif ( $a -> while ) : $b ; else : "),
        ("", "; else A :: try "),
        ("", "A :: try case 1 : "),
        ("", "case A :: try "),
        ("", "fn : endswitch "),
        ("", ", 1 => A :: try "),
        ("", "get => A :: try "),
        ("", "const use function a b ; "),
        ("", "use function a else ; use "),
        ("", "} { , for ( "),
        ("] match ( 1 ) { ", ", A :: try "),
        ("] new class ( 1 ) { ", "try "),
        ("1 + enum A { ", "try "),
        ("switch ( 1 ) { a ; ", "case A :: try ; "),
        ("switch ( 1 ) : a ; ", "case A :: try ; "),
        ("if ( 1 ) : else : ", "; elseif ( $a -> while ) : "),
        ("class A { use B public $a { get => ", "match "),
        ("class A { use B const C ", "a match ( ) "),
        ("class A { function f function } ", "try "),
        ("class A { if 1 : } ", "try "),
        ("$a = match ( 1 ) ", "( int ) "),
        ("$a = function ( $a = C ? 1 : 2 ) ", "( int ) "),
        ("while fn ) ", "( array $b , ? A $c ) "),
        ("< ", "{ function f ( ) { } } "),
        ("function use ", "isset , "),
        ("$a = fn 1 ", "? array $b , "),
        ("function ( ", "? "),
        ("class A { use B function f() { ", "try "),
        ("", "const public function f ( ) { } "),
        ("if ) ", "( int ) "),
        ("$a = fn ", "( int ) "),
        ("fn ( ", "array "),
        ("$ ", "( int ) "),
        ("", "} ? function => } { "),
        ("function f ", "( array ) -> "),
        ("", "break ; case A :: IF : case B :: SWITCH : "),
        ("$a ", "= new class { } { } "),
        ("$a ", "= match (1) { } { 1 } "),
        ("$a ", "= function ( ) { } { 1 } "),
        ("", "; elseif ( $c -> while ) : $d -> if ; "),
        ("", "do ; function f ( ) { } "),
        ("", "1 ? 2 do : function f ( ) { } "),
        (
            "function 1 use ",
            "( ? array $b , array $c = [ ] ) : ? array ",
        ),
        ("function f ( A $a = array 1 ) { :: } ", "( int ) "),
        ("", "abstract \\ class A } { "),
        ("", "] A :: trait A } { "),
        ("", "#[ ] enum } { "),
    ] {
        assert!(grows(before, part), "{before}{part}");
    }
}

#[test]
fn a_right_source_is_read_whole_however_many_heads_it_has() {
    for head in [
        "switch ((int) $a) { case 1: f(); }",
        "$a = function (A&B $b) { f(); };",
        "$a = match (isset($b)) { true => new C };",
        "f(match: 1);",
    ] {
        assert!(whole(&head.repeat(200)), "{head}");
    }
}

#[test]
fn a_head_counts_one_more_until_its_brace_is_there() {
    for (source, most) in [
        // The body, the `switch`, its parenthesis and that of the cast.
        ("switch ((int) $a) {}", 4),
        ("switch (($a", 4),
        ("switch (($a)) { f(g(1)); }", 4),
        ("switch (($a)): f(g(1)); endswitch;", 4),
        ("switch (($a)); { f(g(h())); }", 5),
    ] {
        assert_eq!(heaviest(source), most, "{source}");
    }
}

#[test]
fn a_word_counts_as_a_body_where_too_much_is_asked() {
    let source = "f(1, match: 1);";
    // The parser reads what is up to the word once, with its value.
    assert_eq!(weighed(source, source.len()), (1, source.len()));
    assert_eq!(weighed(source, source.len() - 1), (2, 0));
    // A table of names is right, though each of them is read up to.
    let names = "A::IF, A::FOR, A::TRY, A::FUNCTION, ".repeat(64);
    assert_eq!(heaviest(&format!("[{names}];")), 1);
}

#[test]
fn the_parser_is_asked_to_read_no_more_than_it_may() {
    let asked = |source: &str| {
        let most = MOST_ASKED + ASKED_OF_EACH * source.len();
        let (_, asked) = weighed(source, Depth::new(source).left);
        (asked, most)
    };
    // Each name is read up to, until no more is left than the next one needs.
    let names = format!("$a = [{}];", "[$a->if(1)], ".repeat(2_000));
    let (read, most) = asked(&names);
    assert!(
        read <= most && read > most - names.len(),
        "{read} of {most}"
    );
    // A `use` is wrong after the first block, and is not asked of again.
    let traits = format!("class A {{ use B {{}}{}", ", B {}".repeat(20_000));
    let (read, _) = asked(&traits);
    assert!((10..200).contains(&read), "{read}");
}

#[test]
fn a_body_with_no_brace_is_open_from_its_head_on() {
    // What the parser reads on in, for each place where it looks for a `{`.
    for part in [
        "function f() g(); ",
        "$a = function () g(); ",
        "switch (1) case 1: f(); ",
        "switch (1); case 1: f(); ",
        "switch (1) ?><?php case 1: f(); ",
        "$a = match (1) 1 => 2; ",
        "try f(); ",
        "try; {} ",
        "try {} catch (A $a) f(); ",
        "try {} finally f(); ",
        "class A f(); ",
        "$a = new class f(); ",
        "interface A f(); ",
        "trait A f(); ",
        "enum A f(); ",
    ] {
        assert!(grows("", part), "{part}");
    }
    // It looks for these only where the `{` is.
    for part in [
        "{} ",
        "namespace A; ",
        "namespace {} ",
        "namespace A {} ",
        "class A { function f(); } ",
        "class A { public $b { get; set {} } } ",
    ] {
        assert_eq!(added(part), 0, "{part}");
    }
}

#[test]
fn what_php_refuses_once_it_is_read_leaves_nothing_open() {
    for part in [
        "function f(static $a) {} ",
        "function f($a = [, 1]) {} ",
        "function f(A&B $a, $a) {} ",
        "class A { public $b { set(array $c) => $this->try; } } ",
        "class A { function f($a = A::IF); } ",
    ] {
        assert_eq!(added(part), 0, "{part}");
    }
}

#[test]
fn a_head_the_parser_says_too_much_of_counts() {
    // PHP refuses each `08`, and the parser goes on after it.
    let head = |often: usize, rest: &str| {
        format!("function f($a = [{}]{rest}) {{}} ", "08, ".repeat(often))
    };
    assert_eq!(added(&head(10, "")), 0);
    assert!(grows("", &head(10, ", $b $c")));
    // What is wrong after them is not among what the parser kept.
    assert!(grows("", &head(200, ", $b $c")));
    assert!(grows("", &head(200, "")));
}

#[test]
fn a_head_that_is_wrong_opens_its_body_before_the_brace() {
    for part in [
        "function f g() {} ",
        "function (f) {} ",
        "function f($a $b) {} ",
        "function f($a b) {} ",
        "function f(A) {} ",
        "function f(A B) {} ",
        "function f(?A|B $a) {} ",
        "function f(&A $a) {} ",
        "function f(...&$a) {} ",
        "function f(&&$a) {} ",
        "function f(, $a) {} ",
        "function f($a = 1 2) {} ",
        "function f($a = ) {} ",
        "function f($a = [1 => 2 => 3]) {} ",
        "function f($a = [1)) {} ",
        "function f($a = g(1]) {} ",
        "function f($a = g(1 => 2)) {} ",
        "function f($a = 1[2, 3]) {} ",
        "function f($a = b::1) {} ",
        "function f($a = \\1) {} ",
        "function f($a = 1\\b) {} ",
        "function f($a = array 1) {} ",
        "function f($a = * 1) {} ",
        "function f(A\\ $a) {} ",
        "function f(): A B {} ",
        "function f(): {} ",
        "function f() use ($a) {} ",
        "$a = function () use () {}; ",
        "$a = function () use (, $b) {}; ",
        "$a = function () use ($b $c) {}; ",
        "$a = function () use (&&$b) {}; ",
        "$a = function () use $b {}; ",
        "$a = function f() {}; ",
        "$a = #[A] function f() {}; ",
        "return function f() {}; ",
        "static function f() {}; ",
        "(int) function f() {}; ",
        "1 ? 2 : function f() {}; ",
        "$a = match (1) { function f() {} => 1 }; ",
        "?><?= function f() {} ?><?php ",
        "switch 1 {} ",
        "switch () {} ",
        "switch (1 2) {} ",
        "$a = match (1, 2) {}; ",
        "$a = match (1 => 2) {}; ",
        "try f() {} ",
        "try {} catch A {} ",
        "try {} catch (A B) {} ",
        "try {} catch ($a) {} ",
        "try {} catch (A $a $b) {} ",
        "try {} catch (A, B $a) {} ",
        "class A B {} ",
        "class A: int {} ",
        "class A extends B, C {} ",
        "class A extends B C {} ",
        "class A implements B extends C {} ",
        "class A implements B|C {} ",
        "$a = new class B {}; ",
        "$a = new class(1 2) {}; ",
        "interface A implements B {} ",
        "interface A extends B, {} ",
        "trait A extends B {} ",
        "enum A extends B {} ",
        "enum A: B C {} ",
    ] {
        assert!(grows("", part), "{part}");
    }
}

#[test]
fn the_code_in_a_string_begins_no_statement() {
    // A function with a name is a statement. In an expression it is one that
    // has no body, and what is in its braces is an index there.
    let open = |outer| {
        let source = "function f() {}";
        let mut depth = Depth::within(source, outer, 0);
        let mut lexer = Lexer::new_at(source, 0);
        loop {
            let token = lexer.next_token();
            if token.kind == TokenKind::Eof {
                return depth.open.len();
            }
            let bytes = token.span.start as usize..token.span.end as usize;
            assert!(depth.take(token.kind, bytes));
        }
    };
    assert_eq!([open(0), open(INSERTED)], [0, 2]);
}

#[test]
fn an_else_is_of_the_innermost_if_inside_a_block_too() {
    // The block weighs two and the last parenthesis one, and each `else` is
    // inside the one before it.
    for often in [10, 20] {
        let source = format!("if (1): {}$a; endif;", "if (1) $a; else ".repeat(often));
        assert_eq!(heaviest(&source), 3 + often);
    }
}

#[test]
fn a_bracket_closes_no_block_that_is_in_it() {
    // The parser skips each of these that closes nothing, and goes on inside.
    for (part, each) in [("({)", 2), ("(if (1):)", 3), ("{if (1):}", 3)] {
        assert_eq!(added(part), each, "{part}");
    }
    assert_eq!(added("if (1): endwhile; "), 2);
    assert_eq!(heaviest(")]}".repeat(10).as_str()), 0);
    assert_eq!(heaviest("([)[("), 2);
}

#[test]
fn an_operator_ends_what_binds_tighter() {
    let rising = [
        "or",
        "xor",
        "and",
        "||",
        "&&",
        "|",
        "^",
        "&",
        "==",
        "<",
        "|>",
        ".",
        "<<",
        "+",
        "*",
        "instanceof",
    ];
    // Each is inside the one before it.
    let row: String = rising.map(|operator| format!("a {operator} ")).concat();
    assert_eq!(heaviest(&row), rising.len());
    // Each is beside the one before it, and ends those that bind tighter.
    for operator in rising {
        assert_eq!(heaviest(&format!("a {operator} ").repeat(10)), 1);
    }
    for (place, operator) in rising.iter().enumerate() {
        let after = format!("{row}a {operator} {}", "(".repeat(rising.len()));
        assert_eq!(
            heaviest(&after),
            place + 1 + rising.len(),
            "after {operator}"
        );
    }
    for alike in ["== != === !== <=>", "< > <= >=", "<< >>", "+ -", "* / %"] {
        let row: Vec<String> = alike.split(' ').map(|one| format!("a {one} ")).collect();
        assert_eq!(heaviest(&row.concat()), 1, "{alike}");
    }
}

#[test]
fn an_operand_goes_on_where_the_two_bind_alike() {
    // The parser ends an operand at what binds looser than it and at nothing
    // else, though no two of its numbers are the same.
    let open = |before| {
        let mut depth = Depth::new("");
        depth.open.push(Open::Operand(20));
        depth.last = Last::Operand;
        depth.infix(TokenKind::Pipe, before, Open::Operand(20));
        depth.weight()
    };
    assert_eq!([open(19), open(20), open(21)], [1, 2, 2]);
}

/// Whether `source` is read whole.
fn whole(source: &str) -> bool {
    fits(source, 0, 0, MOST_ASKED).is_some()
}

#[test]
fn a_source_may_weigh_the_most_and_no_more() {
    assert!(whole(&"[".repeat(MOST_BRACKETS)));
    assert!(!whole(&"[".repeat(MOST_BRACKETS + 1)));
    let inserted = |around: usize| whole(&format!("{}\"{{$a}}\"", "[".repeat(around)));
    assert!(inserted(MOST_BRACKETS - INSERTED));
    assert!(!inserted(MOST_BRACKETS - INSERTED + 1));
}

#[test]
fn the_code_inside_a_string_weighs_too() {
    let deep = format!("[{}", "[".repeat(MOST_BRACKETS));
    for (before, after, read) in [
        ("\"{$a", "}\"", false),
        ("\"${a", "}\"", false),
        ("\"{$b} {$a", "}\"", false),
        ("\"\\\\{$a", "}\"", false),
        ("\"{$a", "", false),
        ("`{$a", "}`", false),
        ("<<<A\n{$a", "}\nA", false),
        ("\"\\{$a", "}\"", true),
        ("\"$a", "\"", true),
        ("\"{$a /*", "*/}\"", true),
        ("'{$a", "}'", true),
        ("<<<'A'\n{$a", "}\nA", true),
    ] {
        assert_eq!(whole(&format!("{before}{deep}{after}")), read, "{before}");
    }
}

#[test]
fn a_string_inside_a_string_weighs_more_than_a_bracket() {
    let nested =
        |often: usize| (0..often).fold("$a".to_owned(), |inner, _| format!("\"{{$a {inner}}}\""));
    let most = MOST_BRACKETS / INSERTED;
    assert!(whole(&nested(most)));
    assert!(!whole(&nested(most + 1)));
}
