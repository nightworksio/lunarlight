//! Every fact of a large PHP application and its Blade templates, in less
//! than five seconds.
//!
//! The sources are generated: ten thousand files and three thousand templates
//! of the size and the mix such an application has. They are read on every
//! core, as a tool reads them.

use std::hint::black_box;
use std::io::{self, Write};
use std::thread::{available_parallelism, scope};

use lunarlight_clock::{Clock, SystemClock};
use lunarlight_facts::{blade, php};

/// How many files there are.
const FILES: usize = 10_000;
/// How many templates there are.
const TEMPLATES: usize = 3_000;
/// How many lines each template has. A template is then about four
/// kilobytes.
const LINES: usize = 6;
/// How many methods each file has. A file is then about five kilobytes.
const METHODS: usize = 7;
/// The milliseconds a full pass may take.
const MOST: i128 = 5_000;

fn main() -> io::Result<()> {
    let files = (0..FILES).map(|file| (Language::Php, source(file)));
    let templates = (0..TEMPLATES).map(|file| (Language::Blade, template(file)));
    let sources: Vec<(Language, String)> = files.chain(templates).collect();
    let bytes: usize = sources.iter().map(|(_, source)| source.len()).sum();
    let threads = available_parallelism()?.get();

    let start = SystemClock.now();
    scope(|threads_of| {
        // Each thread takes every so many, so that each has templates too.
        for first in 0..threads {
            let sources = &sources;
            threads_of.spawn(move || {
                for (language, source) in sources.iter().skip(first).step_by(threads) {
                    black_box(match language {
                        Language::Php => php::read(source),
                        Language::Blade => blade::read(source),
                    });
                }
            });
        }
    });
    let taken = SystemClock.now().duration_since(start).as_millis();

    let megabytes = bytes / 1_000_000;
    writeln!(
        io::stdout(),
        "{FILES} files and {TEMPLATES} templates, {megabytes} MB, {threads} threads: {taken} ms"
    )?;
    if taken > MOST {
        return Err(io::Error::other(format!(
            "a full pass takes over {MOST} ms"
        )));
    }
    Ok(())
}

/// The language a source is in.
#[derive(Clone, Copy)]
enum Language {
    Php,
    Blade,
}

/// The source of one template: a layout it extends, sections, loops,
/// components, echoes and text.
fn template(file: usize) -> String {
    let line = |line: usize| {
        format!(
            r#"
    @if ($cart->lines()->isNotEmpty())
        <h2 class="cart__title">{{{{ __('carts.title{line}', ['count' => $cart->count()]) }}}}</h2>
        {{{{-- One row for each line, with what it costs. --}}}}
        @foreach ($cart->lines() as $item)
            <x-cart.line :line="$item" class="cart__line" wire:key="line-{{{{ $item->id }}}}">
                <span>{{{{ $item->name }}}}</span> costs {{!! money($item->price, 'EUR') !!}}
            </x-cart.line>
        @endforeach
    @else
        <p>Your cart is empty. @lang('carts.empty{line}')</p>
    @endif
"#
        )
    };
    let lines: String = (0..LINES).map(line).collect();
    format!(
        "@extends('layouts.app')

@section('title', 'Cart {file}')

@section('content')
<div class=\"cart\">{lines}</div>
@endsection
"
    )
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
