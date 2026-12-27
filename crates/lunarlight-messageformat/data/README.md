# The locale data

`locales.txt` holds what this crate uses of the Unicode
[CLDR](https://cldr.unicode.org), whose release is on its first line. It is
under the [Unicode License V3](LICENSE.txt).

Never edit it. Take a newer release with the commands at the top of
[`regenerate.py`](regenerate.py), which writes the plural vectors too, and run
them.

Every implementation reads the same file. A line is a kind, then its fields,
with a `;` before each. Tags are in lower case, with spaces between them.

| Kind | Its fields |
|------|------------|
| `cardinal`, `ordinal` | The tags that have these plural rules, then the categories. Each is its name, its samples, and its rule, which `other` does not have. |
| `percent` | The tags that write a percentage like this, with a 0 for the number. The others write `0%`. |

A locale that is on no line of a kind of rules has those of `und`: `other`
alone. A language whose rules are `und`'s has no line, and its region has
one only where it differs from its language. A rule is written as in
[CLDR](https://www.unicode.org/reports/tr35/tr35-numbers.html#Language_Plural_Rules),
with `&` for `and`, `|` for `or`, and no spaces.

The samples are CLDR's `@integer` samples, a `/`, and its `@decimal`
samples, each a list of entries with commas between them, and `…` after it
where CLDR's list goes on. An entry is a number, or a range written
`first~last`, as CLDR writes it.

At most 8 of each kind are kept; an entry
written with an exponent, as `1c6`, is left out, since a number of a message
has none; and either makes the list go on. The first number of the first
entry is the first number the category is for.

Which way a locale is written is `lunarlight-locale`'s to say, from the
script its likely subtags give.

## Laravel's plural rules

`laravel.txt` holds the rule by which Laravel's translator takes a form
for a count in each locale it names. It is written by hand from
`MessageSelector::getPluralIndex` of `illuminate/translation`, which is
under the MIT licence and says its rules are derived from the Zend
Framework's, under the new BSD licence. Both texts are in
[`LICENSE-laravel.txt`](LICENSE-laravel.txt).

Its first line is `laravel-message-selector` and the day
`src/Illuminate/Translation/MessageSelector.php` of `laravel/framework`
was last changed when the table was read from it: the commit
`c5f312c7eabe2d25928ead821ac4fbd997dff38e` of the `13.x` branch, where
the file is the blob `48c9b3bef52fe3a555b5d913c94df46cabf32e75`.

`pins.py` names the table once the file has changed since. Read the
file again then, and write the day and the commit here.

Each line after it is the locales of one rule, as Laravel writes them and
with spaces between them, a tab, and the rule as a gettext `Plural-Forms`
value. The lines are in the order of Laravel's branches. A locale on no
line has one form.
