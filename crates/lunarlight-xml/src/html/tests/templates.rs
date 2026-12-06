use super::*;

#[test]
fn template_syntax_in_an_attribute_is_its_value() {
    let text = "<a href=\"{{ $url }}\">Go</a>";
    let link = tree(text);
    let href = link.attribute("href").expect("an href");
    assert_eq!(href.value(), "{{ $url }}");
    assert_eq!(href.value_span(), 9..19);
    assert_eq!(&text[href.value_span()], "{{ $url }}");
    assert_eq!(&text[href.outer()], "href=\"{{ $url }}\"");
    assert_eq!(link.start_tag(), 0..21);
    assert_eq!(link.end_tag(), Some(23..27));
    assert_eq!(&text[link.inner()], "Go");
    for (text, value) in [
        (
            "<a class=\"{{ $on ? 'a' : 'b' }}\">",
            "{{ $on ? 'a' : 'b' }}",
        ),
        ("<a title='{{ __(\"Hi\") }}'>", "{{ __(\"Hi\") }}"),
        (
            "<a href=\"{{ route('x', ['a' => 1]) }}\">",
            "{{ route('x', ['a' => 1]) }}",
        ),
        (
            "<img alt=\"{% trans %}Logo{% endtrans %}\">",
            "{% trans %}Logo{% endtrans %}",
        ),
    ] {
        let element = tree(text);
        assert_eq!(element.attributes()[0].value(), value, "{text}");
    }
}

#[test]
fn template_syntax_in_text_is_text() {
    let text = "<p>{{ __('x') }}</p>";
    let events = events(text);
    let Event::Text(said) = &events[1] else {
        panic!("a text")
    };
    assert_eq!(said.as_str(), "{{ __('x') }}");
    assert_eq!(said.outer(), 3..16);
    assert_eq!(said.inner(), 3..16);
    assert_eq!(events[2], Event::End(16..20));
    for text in [
        "<p>@lang('mail.hello', ['name' => $name])</p>",
        "<p>{!! $html !!}</p>",
        "<p>{{-- a note --}}</p>",
        "<p>@if($count < 2) one @else many @endif</p>",
        "<p>{% if a %}{{ a|e }}{% endif %}{# note #}</p>",
        "<p>{{ $a->b }} &amp; {{ $c >= 1 }}</p>",
    ] {
        assert_eq!(steps(text).len(), 4, "{text}");
        let events = super::events(text);
        let Event::Text(said) = &events[1] else {
            panic!("{text}: a text")
        };
        assert_eq!(said.outer(), 3..text.len() - 4, "{text}");
    }
}

#[test]
fn template_syntax_in_a_tag_keeps_its_bytes() {
    for text in [
        "<div {{ $attributes }}>x</div>",
        "<input value={{ $v }}>",
        "<p @if($a) class=\"a\" @endif>x</p>",
        "<td {{ $attributes->merge(['class' => 'x']) }}>x</td>",
        "<p>{% if a<b %}x{% endif %}</p>",
    ] {
        let events = events(text);
        assert!(matches!(events[0], Event::Start(_)), "{text}");
    }
    let element = tree("<input value={{ $v }}>");
    let names: Vec<&str> = element
        .attributes()
        .iter()
        .map(crate::Attribute::name)
        .collect();
    assert_eq!(names, ["value", "$v", "}}"]);
    assert_eq!(element.value("value"), Some("{{"));
}

/// An email template as one is written by hand: tables for layout, styles
/// inline and in a `<style>` block, conditional comments for Outlook, void
/// tags, named references, and Blade in attributes and text.
const EMAIL: &str = r##"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">
<html xmlns="http://www.w3.org/1999/xhtml" lang="{{ str_replace('_', '-', app()->getLocale()) }}">
<head>
<meta http-equiv="Content-Type" content="text/html; charset=UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>{{ config('app.name') }} &ndash; @lang('mail.welcome.title')</title>
<style type="text/css">
  body { margin: 0; padding: 0; }
  td > a:hover { color: #ff6600 !important; }
  @media only screen and (max-width: 600px) { .inner { width: 100% !important; } }
</style>
<!--[if mso]><style>table { border-collapse: collapse; }</style><![endif]-->
</head>
<body style="margin:0;padding:0;background:#f4f4f4">
<table role=presentation width="100%" cellpadding=0 cellspacing=0 border=0 bgcolor=#f4f4f4>
  <tr>
    <td align=center style="padding:24px 0">
      <table class="inner" width=600 cellpadding="0" cellspacing="0">
        <tr><td><img src="{{ asset('img/logo.png') }}" alt="{{ config('app.name') }}" width=120 height=40 style="display:block;border:0"></td></tr>
        <tr>
          <td style="font-family:Arial,sans-serif;font-size:16px;line-height:24px;color:#333333">
            <h1 style="font-size:22px;margin:0 0 16px">@lang('mail.welcome.heading', ['name' => $user->name])</h1>
            <p style="margin:0 0 16px">{{ __('Thanks for joining :app.', ['app' => config('app.name')]) }}<br>
            {{ __('Your account is ready.') }}&nbsp;{{ __('Click below to start.') }}</p>
            @if($trial)
            <p>{{ trans_choice('mail.trial_days', $days) }}</p>
            @endif
            <table cellpadding=0 cellspacing=0><tr><td bgcolor="#ff6600" style="border-radius:4px">
              <a href="{{ $url }}" target=_blank style="color:#ffffff;text-decoration:none;padding:12px 24px;display:inline-block">{{ __('Get started') }}&nbsp;&rarr;</a>
            </td></tr></table>
            <hr style="border:0;border-top:1px solid #eeeeee;margin:24px 0">
            <p style="font-size:12px;color:#999999">&copy; {{ date('Y') }} {{ config('app.name') }}. {{ __('All rights reserved.') }}<o:p></o:p>
          </td>
        </tr>
      </table>
    </td>
  </tr>
</table>
</body>
</html>
"##;

#[test]
fn an_email_template_reads_and_writes_back_unchanged() {
    let events = events(EMAIL);
    let written: String = events
        .iter()
        .filter_map(span)
        .map(|range| &EMAIL[range])
        .collect();
    assert_eq!(written, EMAIL);
    let starts = events
        .iter()
        .filter(|e| matches!(e, Event::Start(_)))
        .count();
    let ends = events.iter().filter(|e| matches!(e, Event::End(_))).count();
    assert_eq!(starts, ends);
    // Nothing is stray in a template written with care.
    assert!(!events.iter().any(|event| matches!(event, Event::Stray(_))));
    let document = crate::parse(EMAIL, options()).expect("it is read");
    let html = document.root();
    assert_eq!(
        html.value("lang"),
        Some("{{ str_replace('_', '-', app()->getLocale()) }}")
    );
    let head = html.child("head").expect("a head");
    let title = head.child("title").expect("a title");
    assert_eq!(
        title.text(),
        "{{ config('app.name') }} \u{2013} @lang('mail.welcome.title')"
    );
    let style = head.child("style").expect("a style");
    assert!(style.text().contains("td > a:hover"));
    let body = html.child("body").expect("a body");
    let cell = body
        .path(&["table", "tr", "td", "table"])
        .expect("the inner table");
    let rows: Vec<&Element<'_>> = cell.children_named("tr").collect();
    assert_eq!(rows.len(), 2);
    let logo = rows[0].path(&["td", "img"]).expect("the logo");
    assert!(logo.is_void());
    assert_eq!(logo.value("alt"), Some("{{ config('app.name') }}"));
    assert_eq!(logo.value("width"), Some("120"));
    let content = rows[1].child("td").expect("the content");
    let paragraphs: Vec<&Element<'_>> = content.children_named("p").collect();
    assert_eq!(paragraphs.len(), 3);
    assert!(
        paragraphs[0]
            .text()
            .contains("{{ __('Your account is ready.') }}\u{a0}{{")
    );
    let footer = paragraphs[2];
    assert!(footer.text().starts_with("\u{a9} {{ date('Y') }}"));
    // The last paragraph's end tag is left out: it ends at `</td>`.
    let close = EMAIL
        .find("</td>\n        </tr>\n      </table>\n    </td>")
        .expect("the cell's end");
    assert_eq!(footer.end_tag(), Some(close..close));
    let button = content
        .path(&["table", "tr", "td", "a"])
        .expect("the button");
    assert_eq!(button.value("href"), Some("{{ $url }}"));
    assert_eq!(button.value("target"), Some("_blank"));
    assert_eq!(button.text(), "{{ __('Get started') }}\u{a0}\u{2192}");
}
