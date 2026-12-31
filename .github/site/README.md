# What site.json is written from, beside the sources

`site_json.py` writes `site.json` from the arch table, the manifests,
`.docs/`, the bindings and the packages. What no source says yet is here,
and it reads these two files as they are:

- `vocabulary.json`: the few words of each layer (`says`), the names of the
  hosts' capabilities and platforms, the text of each host's note, the
  languages with their carriers and install lines, and the registries with
  their probes.
- `hosts.json`: what each of Moth's hosts offers an application, as the
  fields of `schemas/site.schema.json`'s `offers`.

The schema holds both, and [the spec](../../.docs/spec/site-json.md) says
where each field of the file is read from.
