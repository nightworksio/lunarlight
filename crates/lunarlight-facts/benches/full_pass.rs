//! Every fact of a large PHP application, in less than five seconds.
//!
//! The sources are generated: ten thousand files of the size and the mix such
//! an application has. They are read on every core, as a tool reads them.

use std::hint::black_box;
use std::io::{self, Write};
use std::thread::{available_parallelism, scope};

use lunarlight_clock::{Clock, SystemClock};
use lunarlight_facts::php;

/// How many files there are.
const FILES: usize = 10_000;
/// How many methods each file has. A file is then about five kilobytes.
const METHODS: usize = 7;
/// The milliseconds a full pass may take.
const MOST: i128 = 5_000;

fn main() -> io::Result<()> {
    let sources: Vec<String> = (0..FILES).map(source).collect();
    let bytes: usize = sources.iter().map(String::len).sum();
    let threads = available_parallelism()?.get();

    let start = SystemClock.now();
    scope(|threads_of| {
        for part in sources.chunks(FILES.div_ceil(threads)) {
            threads_of.spawn(move || {
                for source in part {
                    black_box(php::read(source));
                }
            });
        }
    });
    let taken = SystemClock.now().duration_since(start).as_millis();

    let megabytes = bytes / 1_000_000;
    writeln!(
        io::stdout(),
        "{FILES} files, {megabytes} MB, {threads} threads: {taken} ms"
    )?;
    if taken > MOST {
        return Err(io::Error::other(format!(
            "a full pass takes over {MOST} ms"
        )));
    }
    Ok(())
}

/// The source of one file: a class with attributes, calls, arrays and text.
fn source(file: usize) -> String {
    let method = |method: usize| {
        format!(
            r#"
    /**
     * Shows what is in the cart, with what it costs in all.
     */
    #[Route('/carts/{{cart}}/{method}', name: 'carts.show{method}')]
    public function show{method}(Request $request, Cart $cart): Response
    {{
        if (! $request->user()->can('view', $cart)) {{
            throw new Forbidden(__('carts.forbidden', ['cart' => $cart->id]));
        }}

        $lines = $cart->lines()->where('open', true)->get()->map(fn ($line) => [
            'name' => $line->name,
            'total' => $line->price * $line->count,
            'label' => "{{$line->count}} of {{$line->name}}",
        ]);

        return view('carts.show', ['lines' => $lines, 'title' => 'Cart ' . $cart->id]);
    }}
"#
        )
    };
    let methods: String = (0..METHODS).map(method).collect();
    format!(
        "<?php\n\nnamespace App\\Carts;\n\nuse App\\Models\\Cart;\n\nfinal class Carts{file} extends Controller\n{{{methods}}}\n"
    )
}
