"""The check of site.json against schemas/site.schema.json, for
site_json.py: a small validator of the keywords the schema is written
with, which refuses a keyword it does not know rather than pass it by.
It needs nothing but Python 3.11 or later."""
import datetime
import json
import re

FORMATS = {
    "date-time": lambda v: bool(re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:\d\d)", v)) and _date(v),
    "uri": lambda v: bool(re.fullmatch(r"[A-Za-z][A-Za-z0-9+.-]*:[^\s]+", v)),
}
KNOWN = {"$schema", "$defs", "$ref", "title", "description", "type", "required", "properties",
         "additionalProperties", "propertyNames", "items", "minItems", "uniqueItems", "enum", "const",
         "pattern", "minLength", "minimum", "format", "if", "then", "else", "not", "dependentRequired"}


def _date(value: str) -> bool:
    try:
        datetime.datetime.fromisoformat(value.replace("Z", "+00:00"))
        return True
    except ValueError:
        return False


TYPES = {"object": dict, "array": list, "string": str, "boolean": bool}


def _typed(value, kind: str) -> bool:
    if kind == "integer":
        return isinstance(value, int) and not isinstance(value, bool)
    return isinstance(value, TYPES[kind])


# What a path names where it names the file as a whole.
WHOLE = "the file"


def validate(value, schema: dict, root: dict | None = None, at: str = "") -> list[str]:
    """What is wrong with `value` by `schema`, each with the path it is at."""
    root = root if root is not None else schema
    unknown = set(schema) - KNOWN
    if unknown:
        raise ValueError(f"the schema uses {sorted(unknown)}, which this check does not know")
    where = at or WHOLE
    errors = []
    if "$ref" in schema:
        target = root
        for part in schema["$ref"].removeprefix("#/").split("/"):
            target = target[part]
        errors += validate(value, target, root, at)
    if "type" in schema and not _typed(value, schema["type"]):
        return errors + [f"{where}: not of type {schema['type']}"]
    errors += _scalar(value, schema, where)
    if isinstance(value, list):
        errors += _array(value, schema, root, at)
    if isinstance(value, dict):
        errors += _object(value, schema, root, at)
    return errors + _applied(value, schema, root, at)


def _scalar(value, schema: dict, where: str) -> list[str]:
    """What is wrong with `value` by the words of `schema` that judge it as
    one value: what it must be, the words it is one of, its text and its
    least."""
    errors = []
    if "const" in schema and value != schema["const"]:
        errors.append(f"{where}: is not {schema['const']!r}")
    if "enum" in schema and value not in schema["enum"]:
        errors.append(f"{where}: {value!r} is not one of its words")
    if isinstance(value, str):
        errors += _string(value, schema, where)
    if isinstance(value, int) and not isinstance(value, bool) and value < schema.get("minimum", value):
        errors.append(f"{where}: below {schema['minimum']}")
    return errors


def _string(value: str, schema: dict, where: str) -> list[str]:
    errors = []
    if "pattern" in schema and not re.search(schema["pattern"], value):
        errors.append(f"{where}: {value!r} does not match {schema['pattern']}")
    if len(value) < schema.get("minLength", 0):
        errors.append(f"{where}: too short")
    if "format" in schema and not FORMATS[schema["format"]](value):
        errors.append(f"{where}: {value!r} is no {schema['format']}")
    return errors


def _array(value: list, schema: dict, root: dict, at: str) -> list[str]:
    where = at or WHOLE
    errors = []
    if len(value) < schema.get("minItems", 0):
        errors.append(f"{where}: fewer than {schema['minItems']} items")
    if schema.get("uniqueItems") and len({json.dumps(v, sort_keys=True) for v in value}) != len(value):
        errors.append(f"{where}: an item twice")
    if "items" in schema:
        for k, item in enumerate(value):
            errors += validate(item, schema["items"], root, f"{at}[{k}]")
    return errors


def _object(value: dict, schema: dict, root: dict, at: str) -> list[str]:
    where = at or WHOLE
    errors = [f"{where}: no {key}" for key in schema.get("required", []) if key not in value]
    for key, item in value.items():
        if "propertyNames" in schema:
            errors += validate(key, schema["propertyNames"], root, f"{at}.{key} (its name)")
        errors += _property(key, item, schema, root, at)
    for key, needed in schema.get("dependentRequired", {}).items():
        if key in value:
            errors += [f"{where}: {key} without {other}" for other in needed if other not in value]
    return errors


def _property(key: str, item, schema: dict, root: dict, at: str) -> list[str]:
    """What is wrong with one field of an object, by its own schema or by `additionalProperties`."""
    properties, others = schema.get("properties", {}), schema.get("additionalProperties")
    if key in properties:
        return validate(item, properties[key], root, f"{at}.{key}")
    if others is False:
        return [f"{at or 'the file'}: a field {key} it does not have"]
    if isinstance(others, dict):
        return validate(item, others, root, f"{at}.{key}")
    return []


def _applied(value, schema: dict, root: dict, at: str) -> list[str]:
    """What `if`, `then`, `else` and `not` find wrong."""
    errors = []
    if "if" in schema:
        branch = "then" if not validate(value, schema["if"], root, at) else "else"
        if branch in schema:
            errors += validate(value, schema[branch], root, at)
    if "not" in schema and not validate(value, schema["not"], root, at):
        errors.append(f"{at or 'the file'}: is what it may not be")
    return errors
