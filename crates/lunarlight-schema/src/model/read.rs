//! A schema read into its types.

use std::collections::BTreeMap;

use super::{
    Constant, Definition, Field, Model, Preset, Rest, Shape, Struct, Tagged, Type, Variant,
};
use crate::compile::{Compiled, Keywords, Schema, TYPES};
use crate::error::{Error, Kind};
use crate::value::{Json, Value, characters};

/// The keywords that have no place in a type, refused by name.
const UNMODELLED: [&str; 11] = [
    "not",
    "if",
    "then",
    "else",
    "contains",
    "minContains",
    "maxContains",
    "patternProperties",
    "propertyNames",
    "dependentSchemas",
    "dependentRequired",
];

/// The keywords that say what a value is, beside which a `$ref` or a lone
/// `allOf` would say it twice.
const SHAPING: [&str; 11] = [
    "type",
    "const",
    "enum",
    "properties",
    "additionalProperties",
    "items",
    "prefixItems",
    "allOf",
    "anyOf",
    "oneOf",
    "$ref",
];

/// The keywords a document's value may have and still be no type of its
/// own, but a list of `$defs`.
const ONLY_DEFINITIONS: [&str; 7] = [
    "$schema",
    "$id",
    "$anchor",
    "$defs",
    "$comment",
    "title",
    "description",
];

impl Schema {
    /// Its types: every named one, and the type of the document it checks.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Unmodelled`] at a keyword or a shape
    /// that has no type, [`Kind::Duplicate`] where two types have one name,
    /// [`Kind::TooDeep`] where types are written in place deeper than the
    /// limits' nesting, and [`Kind::TooMuch`] where the types written are
    /// more work than the limits take.
    pub fn model(&self) -> Result<Model, Error> {
        let mut names: BTreeMap<usize, String> = BTreeMap::new();
        let mut taken: BTreeMap<String, usize> = BTreeMap::new();
        let mut name = |id: usize, called: String| -> Result<(), Error> {
            if taken.contains_key(&called) {
                return Err(self.error(Kind::Duplicate, id, None));
            }
            taken.insert(called.clone(), id);
            names.insert(id, called);
            Ok(())
        };
        for id in 0..self.compiled.len() {
            if let Some(document) = self.roots.iter().position(|root| *root == id) {
                let stem = stem(self.documents.get(document).map_or("", String::as_str));
                let typed = self.keywords(id).is_some_and(|keywords| {
                    keywords
                        .present
                        .iter()
                        .any(|key| !ONLY_DEFINITIONS.contains(key))
                });
                if typed && !stem.is_empty() {
                    name(id, stem.to_owned())?;
                }
            }
            if let Some(keywords) = self.keywords(id) {
                for (called, definition) in &keywords.definitions {
                    name(*definition, called.clone())?;
                }
            }
        }
        let mut reader = Reader {
            schema: self,
            names: &names,
            visiting: Vec::new(),
            read: BTreeMap::new(),
            deepest: 0,
            budget: Budget {
                work: 0,
                most: self.limits.most_work(),
            },
        };
        let mut definitions = Vec::with_capacity(taken.len());
        for (called, id) in &taken {
            let shape = match reader.body(*id)? {
                Type::Inline(shape) => *shape,
                other => Shape::Alias(other),
            };
            definitions.push(Definition {
                name: called.clone(),
                doc: reader.doc(*id),
                shape,
            });
        }
        let entry = reader.refer(self.entry)?;
        Ok(Model { definitions, entry })
    }
}

/// The last segment of a document's name, without its extension.
fn stem(name: &str) -> &str {
    let last = name.rsplit('/').next().unwrap_or(name);
    match last.rfind('.') {
        Some(dot) if dot > 0 => last.get(..dot).unwrap_or(last),
        _ => last,
    }
}

/// One of the options of a union, with the fields written beside the union
/// joined to its own, or the fields of the schema it is a `$ref` to.
struct Branch {
    /// The option's `description` or `title`, or else that of the schema
    /// it is a `$ref` to.
    doc: Option<String>,
    properties: Vec<(String, usize)>,
    required: Vec<String>,
    additional: Option<usize>,
    /// Whether the schema it stands for reads as an object and nothing
    /// else, which only a branch that may hold a tag is.
    object: bool,
    /// Whether the option, or a schema it reaches by references alone, is
    /// marked a secret.
    secret: bool,
}

/// `ty` as a secret: where it may be null, what it is where it is not, as
/// that it is null is no secret of its own, and `null` alone holds none.
fn secret(ty: Type) -> Type {
    match ty {
        Type::Null | Type::Secret(_) => ty,
        Type::Nullable(inner) => Type::Nullable(Box::new(secret(*inner))),
        other => Type::Secret(Box::new(other)),
    }
}

/// `own`, each of its fields and every other member a secret.
fn secret_struct(own: Struct) -> Struct {
    Struct {
        fields: own
            .fields
            .into_iter()
            .map(|field| Field {
                ty: secret(field.ty),
                ..field
            })
            .collect(),
        rest: match own.rest {
            Rest::Typed(one) => Rest::Typed(Box::new(secret(*one))),
            rest => rest,
        },
    }
}

/// A tagged union's tag, and each of its branches with the value it holds
/// under the tag.
struct Tagging<'b> {
    tag: String,
    variants: Vec<(&'b Branch, String)>,
}

/// Whether an option of a union is its null option: `"type": "null"` and
/// nothing else that says what a value is. An option that says more is
/// read as any other, so what it says beside is refused as it is
/// anywhere else.
fn is_null(keywords: &Keywords) -> bool {
    keywords.types == Some(1)
        && keywords
            .present
            .iter()
            .all(|key| *key == "type" || !(SHAPING.contains(key) || UNMODELLED.contains(key)))
}

/// Whether a schema reads as an object alone: one with no `type` but
/// `object`, and nothing beside that reads it as another shape.
fn is_object(keywords: &Keywords) -> bool {
    keywords.reference.is_none()
        && keywords.all_of.is_empty()
        && keywords.any_of.is_empty()
        && keywords.one_of.is_empty()
        && keywords.enumeration.is_none()
        && keywords.constant.is_none()
        && matches!(keywords.types, None | Some(4))
}

/// A schema read in place, kept to be written again wherever else it is
/// reached.
struct Read {
    ty: Type,
    /// What writing it again costs: [`weight`].
    weight: u64,
    /// How many schemas deeper than itself reading it reached in place.
    height: usize,
}

/// The work a model has done, and the most it may.
struct Budget {
    work: u64,
    most: u64,
}

impl Budget {
    /// `cost` more work done, refused past the most.
    fn spend(&mut self, cost: u64) -> Result<(), Error> {
        self.work = self.work.saturating_add(cost);
        if self.work > self.most {
            return Err(Error::unfinished(Kind::TooMuch { limit: self.most }));
        }
        Ok(())
    }
}

/// What a type costs to write: one for it and for each type in it, each
/// field, each variant and each constant, and the characters of each name,
/// doc, tag, format and constant it holds. A type is as large as this, so
/// work spent by it bounds what a model holds.
fn weight(ty: &Type) -> u64 {
    let text = |text: Option<&str>| text.map_or(0, characters);
    let inner = match ty {
        Type::Any | Type::Null | Type::Boolean => 0,
        Type::Integer(format) | Type::Number(format) | Type::String(format) => {
            text(format.as_deref())
        }
        Type::Enum(values) => values.iter().fold(0_u64, |sum, value| {
            sum.saturating_add(constant_weight(value))
        }),
        Type::List(one) | Type::Map(one) | Type::Nullable(one) | Type::Secret(one) => weight(one),
        Type::Tuple(types) => weights(types),
        Type::Named(name) => characters(name),
        Type::Inline(shape) => match shape.as_ref() {
            Shape::Struct(fields) => struct_weight(fields),
            Shape::Tagged(tagged) => {
                tagged
                    .variants
                    .iter()
                    .fold(characters(&tagged.tag), |sum, variant| {
                        sum.saturating_add(1)
                            .saturating_add(characters(&variant.value))
                            .saturating_add(text(variant.doc.as_deref()))
                            .saturating_add(struct_weight(&variant.fields))
                    })
            }
            Shape::Untagged(types) => weights(types),
            Shape::Alias(one) => weight(one),
        },
    };
    inner.saturating_add(1)
}

/// The weight of a constant: one, and the characters of a number or a
/// string.
fn constant_weight(value: &Constant) -> u64 {
    let written = match value {
        Constant::Null | Constant::Bool(_) => 0,
        Constant::Number(written) | Constant::String(written) => characters(written),
    };
    written.saturating_add(1)
}

/// The weight of a default: that of the value it is, or one.
fn preset_weight(preset: Option<&Preset>) -> u64 {
    match preset {
        None => 0,
        Some(Preset::Constant(value)) => constant_weight(value),
        Some(_) => 1,
    }
}

/// The weight of each of `types`, together.
fn weights(types: &[Type]) -> u64 {
    types
        .iter()
        .fold(0_u64, |sum, one| sum.saturating_add(weight(one)))
}

/// The weight of the fields and the rest of a struct: one for each field,
/// with its name's and its doc's characters and its type's weight.
fn struct_weight(shape: &Struct) -> u64 {
    let rest = match &shape.rest {
        Rest::Closed | Rest::Open => 0,
        Rest::Typed(one) => weight(one),
    };
    shape.fields.iter().fold(rest, |sum, field| {
        sum.saturating_add(1)
            .saturating_add(characters(&field.name))
            .saturating_add(field.doc.as_deref().map_or(0, characters))
            .saturating_add(preset_weight(field.preset.as_ref()))
            .saturating_add(weight(&field.ty))
    })
}

/// What reads the types of one schema.
///
/// A schema is read in place where it is referred to and has no name, and
/// one reached in many places is the same type in each: it is read once,
/// kept, and written again wherever else it is reached. What is written
/// is spent as work, by its weight, so schemas that refer each to the next
/// twice, which would write a type for each of the ways down, are refused
/// as too much rather than written past what the limits take.
struct Reader<'s> {
    schema: &'s Schema,
    names: &'s BTreeMap<usize, String>,
    /// The schemas being read in place, which a reference back to is a
    /// type that holds itself with no name to hold it by.
    visiting: Vec<usize>,
    /// Each schema read in place, by its id.
    read: BTreeMap<usize, Read>,
    /// How many schemas within each other the reading has reached, at
    /// most, since the schema being read was begun.
    deepest: usize,
    budget: Budget,
}

impl<'s> Reader<'s> {
    fn refused(&self, id: usize, keyword: &str) -> Error {
        self.schema.error(Kind::Unmodelled, id, Some(keyword))
    }

    /// The `description` of the schema `id`, or its `title`, as written.
    fn written(&self, id: usize) -> Option<&'s str> {
        let schema: &'s Schema = self.schema;
        let keywords = schema.keywords(id)?;
        keywords
            .description
            .as_deref()
            .or(keywords.title.as_deref())
    }

    /// The `description` of the schema `id`, or its `title`.
    fn doc(&self, id: usize) -> Option<String> {
        self.written(id).map(str::to_owned)
    }

    /// The type of the schema `id` where something refers to it: its name
    /// where it has one, and otherwise its type read in place, or written
    /// again where it was read before.
    fn refer(&mut self, id: usize) -> Result<Type, Error> {
        if let Some(name) = self.names.get(&id) {
            return Ok(Type::Named(name.clone()));
        }
        // A type that holds itself is written by its name, and this one has
        // none: it is refused at the schema reached again, as a cycle is.
        if self.visiting.contains(&id) {
            return Err(self.schema.error(Kind::Unmodelled, id, None));
        }
        let start = self.visiting.len();
        let most = self.schema.limits.most_nesting();
        if start >= most {
            return Err(self.schema.error(self.schema.limits.too_deep(), id, None));
        }
        // What reads in place without a fault reads the same wherever it is
        // reached, but for how deep it reaches: one reached where it would
        // reach past the nesting is read again, and refused where reading
        // it is.
        if let Some(read) = self.read.get(&id)
            && start.saturating_add(read.height) < most
        {
            self.budget.spend(read.weight)?;
            self.deepest = self.deepest.max(start.saturating_add(read.height));
            return Ok(read.ty.clone());
        }
        let outer = std::mem::replace(&mut self.deepest, start);
        self.visiting.push(id);
        let read = self.body(id);
        self.visiting.pop();
        let height = self.deepest.saturating_sub(start);
        self.deepest = self.deepest.max(outer);
        let ty = read?;
        let cost = weight(&ty);
        self.budget.spend(cost)?;
        self.read.insert(
            id,
            Read {
                ty: ty.clone(),
                weight: cost,
                height,
            },
        );
        Ok(ty)
    }

    /// The type the schema `id` itself says, one work spent for reading it,
    /// a secret where the schema is marked as one.
    fn body(&mut self, id: usize) -> Result<Type, Error> {
        let ty = self.said(id)?;
        let marked = self
            .schema
            .keywords(id)
            .is_some_and(|keywords| keywords.secret);
        Ok(if marked { secret(ty) } else { ty })
    }

    /// The type the schema `id` itself says, whoever may see it.
    fn said(&mut self, id: usize) -> Result<Type, Error> {
        self.budget.spend(1)?;
        let keywords = match self.schema.compiled.get(id) {
            Some(Compiled::Keywords(keywords)) => keywords,
            Some(Compiled::Bool(false)) => {
                return Err(self.schema.error(Kind::Unmodelled, id, None));
            }
            _ => return Ok(Type::Any),
        };
        if let Some(keyword) = keywords
            .present
            .iter()
            .find(|key| UNMODELLED.contains(*key))
        {
            return Err(self.refused(id, keyword));
        }
        let shaping = |besides: &str| {
            keywords
                .present
                .iter()
                .any(|key| *key != besides && SHAPING.contains(key))
        };
        if let Some(reference) = keywords.reference {
            if shaping("$ref") {
                return Err(self.refused(id, "$ref"));
            }
            return self.refer(reference);
        }
        if !keywords.all_of.is_empty() {
            return match keywords.all_of.as_slice() {
                [only] if !shaping("allOf") => self.refer(*only),
                _ => Err(self.refused(id, "allOf")),
            };
        }
        if !keywords.one_of.is_empty() && !keywords.any_of.is_empty() {
            return Err(self.refused(id, "anyOf"));
        }
        let options = if keywords.one_of.is_empty() {
            &keywords.any_of
        } else {
            &keywords.one_of
        };
        if !options.is_empty() {
            let keyword = if keywords.one_of.is_empty() {
                "anyOf"
            } else {
                "oneOf"
            };
            return self.union(id, keywords, options, keyword);
        }
        if let Some(values) = &keywords.enumeration {
            return self.constants(id, "enum", values);
        }
        if let Some(constant) = &keywords.constant {
            return self.constants(id, "const", std::slice::from_ref(constant));
        }
        let Some(set) = keywords.types else {
            if !keywords.properties.is_empty() || keywords.additional_properties.is_some() {
                return self.object(keywords);
            }
            if !keywords.prefix_items.is_empty() || keywords.items.is_some() {
                return self.array(id, keywords);
            }
            return Ok(Type::Any);
        };
        self.typed(id, keywords, set)
    }

    /// The type of a schema whose `type` names the types of `set`: each
    /// one it names, one of them where it names several, and null beside
    /// them where it names null.
    fn typed(&mut self, id: usize, keywords: &Keywords, set: u8) -> Result<Type, Error> {
        let mut types = Vec::new();
        for (name, bit) in TYPES {
            // A number holds every integer, so `["number", "integer"]` is a
            // number.
            let held = name == "integer" && set & 16 != 0;
            if name == "null" || set & bit == 0 || held {
                continue;
            }
            types.push(match name {
                "boolean" => Type::Boolean,
                "object" => self.object(keywords)?,
                "array" => self.array(id, keywords)?,
                "number" => Type::Number(keywords.format.clone()),
                "string" => Type::String(keywords.format.clone()),
                _ => Type::Integer(keywords.format.clone()),
            });
        }
        let one = match types.len() {
            0 => return Ok(Type::Null),
            1 => types.pop().unwrap_or(Type::Any),
            _ => Type::Inline(Box::new(Shape::Untagged(types))),
        };
        Ok(if set & 1 != 0 {
            Type::Nullable(Box::new(one))
        } else {
            one
        })
    }

    /// The closed set of `values`, which are each null, a boolean, a
    /// number or a string. An empty set holds no value, as `false` does,
    /// so it has no type.
    fn constants(&self, id: usize, keyword: &str, values: &[Json]) -> Result<Type, Error> {
        if values.is_empty() {
            return Err(self.refused(id, keyword));
        }
        values
            .iter()
            .map(|value| match &value.value {
                Value::Null => Ok(Constant::Null),
                Value::Bool(one) => Ok(Constant::Bool(*one)),
                Value::Number(_, written) => Ok(Constant::Number(written.clone())),
                Value::String(text) => Ok(Constant::String(text.as_str().to_owned())),
                Value::Array(_) | Value::Object(_) => Err(self.refused(id, keyword)),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Type::Enum)
    }

    /// An array: a tuple where it has `prefixItems`, closed by `items:
    /// false` or left open, and otherwise a list.
    fn array(&mut self, id: usize, keywords: &Keywords) -> Result<Type, Error> {
        if keywords.prefix_items.is_empty() {
            return Ok(Type::List(Box::new(match keywords.items {
                Some(items) => self.refer(items)?,
                None => Type::Any,
            })));
        }
        if let Some(items) = keywords.items
            && !matches!(self.schema.compiled.get(items), Some(Compiled::Bool(false)))
        {
            return Err(self.refused(id, "items"));
        }
        let mut places = Vec::with_capacity(keywords.prefix_items.len());
        for item in &keywords.prefix_items {
            places.push(self.refer(*item)?);
        }
        Ok(Type::Tuple(places))
    }

    /// An object: a struct where it has `properties`, and otherwise a map.
    fn object(&mut self, keywords: &Keywords) -> Result<Type, Error> {
        if keywords.properties.is_empty() {
            return Ok(match keywords.additional_properties {
                Some(rest) => match self.schema.compiled.get(rest) {
                    Some(Compiled::Bool(false)) => Type::Inline(Box::new(Shape::Struct(Struct {
                        fields: Vec::new(),
                        rest: Rest::Closed,
                    }))),
                    Some(Compiled::Bool(true)) => Type::Map(Box::new(Type::Any)),
                    _ => Type::Map(Box::new(self.refer(rest)?)),
                },
                None => Type::Map(Box::new(Type::Any)),
            });
        }
        let fields = self.fields(&keywords.properties, &keywords.required, &[])?;
        let rest = self.rest(keywords.additional_properties)?;
        Ok(Type::Inline(Box::new(Shape::Struct(Struct {
            fields,
            rest,
        }))))
    }

    /// The fields of `properties`, but those named in `leaving`. Each is
    /// spent before it is written, one and its name's and doc's
    /// characters, as the fields beside a union are written for each of
    /// its options.
    fn fields(
        &mut self,
        properties: &[(String, usize)],
        required: &[String],
        leaving: &[&str],
    ) -> Result<Vec<Field>, Error> {
        let mut fields = Vec::with_capacity(properties.len());
        for (name, id) in properties {
            if leaving.contains(&name.as_str()) {
                continue;
            }
            let doc = self.written(*id);
            let schema: &'s Schema = self.schema;
            let preset = schema.keywords(*id).and_then(|own| own.preset.as_ref());
            self.budget.spend(
                characters(name)
                    .saturating_add(doc.map_or(0, characters))
                    .saturating_add(preset_weight(preset))
                    .saturating_add(1),
            )?;
            fields.push(Field {
                name: name.clone(),
                ty: self.refer(*id)?,
                required: required.contains(name),
                doc: doc.map(str::to_owned),
                preset: preset.cloned(),
            });
        }
        Ok(fields)
    }

    /// What members beside its fields `additionalProperties` lets an
    /// object have.
    fn rest(&mut self, additional: Option<usize>) -> Result<Rest, Error> {
        Ok(match additional {
            None => Rest::Open,
            Some(rest) => match self.schema.compiled.get(rest) {
                Some(Compiled::Bool(false)) => Rest::Closed,
                Some(Compiled::Bool(true)) => Rest::Open,
                _ => Rest::Typed(Box::new(self.refer(rest)?)),
            },
        })
    }

    /// The union of `options`, the fields of `keywords` joined to each.
    fn union(
        &mut self,
        id: usize,
        keywords: &Keywords,
        options: &[usize],
        keyword: &str,
    ) -> Result<Type, Error> {
        let joined = !keywords.properties.is_empty();
        let null = |option: &usize| self.schema.keywords(*option).is_some_and(is_null);
        let nullable = options.iter().any(null);
        let present: Vec<usize> = options
            .iter()
            .copied()
            .filter(|option| !null(option))
            .collect();
        if present.is_empty() {
            return Ok(Type::Null);
        }
        // Each option is read as it is alone first, so whatever it or a
        // schema it reaches in place says that has no type is refused the
        // same whether or not the options turn out to tag.
        let mut alone = Vec::with_capacity(present.len());
        for option in &present {
            alone.push(self.refer(*option)?);
        }
        let branches = self.branches(id, keywords, &present, keyword)?;
        let one = match self.tag_of(&branches) {
            Some(tagging) => Type::Inline(Box::new(self.tagged(tagging)?)),
            None => self.untagged(alone, &branches, joined)?,
        };
        Ok(if nullable {
            Type::Nullable(Box::new(one))
        } else {
            one
        })
    }

    /// Each of the `present` options of a union as a branch that may hold
    /// a tag, the fields of `keywords` joined to each; none for an option
    /// that is no schema of keywords, nor reaches one.
    fn branches(
        &self,
        id: usize,
        keywords: &Keywords,
        present: &[usize],
        keyword: &str,
    ) -> Result<Vec<Option<Branch>>, Error> {
        let joined = !keywords.properties.is_empty();
        let mut branches = Vec::with_capacity(present.len());
        for option in present {
            let Some(own) = self.schema.keywords(*option) else {
                if joined {
                    return Err(self.refused(id, keyword));
                }
                branches.push(None);
                continue;
            };
            if joined && own.reference.is_some() {
                return Err(self.refused(id, keyword));
            }
            let (target, marked) = self.through(*option);
            let Some(own) = self.schema.keywords(target) else {
                branches.push(None);
                continue;
            };
            let doc = self.doc(*option).or_else(|| self.doc(target));
            let mut properties = if joined {
                keywords.properties.clone()
            } else {
                Vec::new()
            };
            for (name, schema) in &own.properties {
                match properties.iter_mut().find(|(known, _)| known == name) {
                    Some(slot) => slot.1 = *schema,
                    None => properties.push((name.clone(), *schema)),
                }
            }
            let mut required = if joined {
                keywords.required.clone()
            } else {
                Vec::new()
            };
            required.extend(own.required.iter().cloned());
            branches.push(Some(Branch {
                doc,
                properties,
                required,
                additional: own.additional_properties.or(if joined {
                    keywords.additional_properties
                } else {
                    None
                }),
                object: is_object(own),
                secret: marked,
            }));
        }
        Ok(branches)
    }

    /// The union of the branches of `tagging`, each told apart by the value
    /// it holds under the tag.
    fn tagged(&mut self, tagging: Tagging<'_>) -> Result<Shape, Error> {
        let Tagging {
            tag,
            variants: branches,
        } = tagging;
        let mut variants = Vec::with_capacity(branches.len());
        for (branch, value) in branches {
            let fields = self.fields(&branch.properties, &branch.required, &[tag.as_str()])?;
            let rest = self.rest(branch.additional)?;
            let own = Struct { fields, rest };
            variants.push(Variant {
                value,
                doc: branch.doc.clone(),
                fields: if branch.secret {
                    secret_struct(own)
                } else {
                    own
                },
            });
        }
        Ok(Shape::Tagged(Tagged { tag, variants }))
    }

    /// The union of options no tag tells apart: each as it reads `alone`,
    /// or, where `joined`, as the struct of its branch. Options that are
    /// all closed sets are one set, and a union of one option is that
    /// option.
    fn untagged(
        &mut self,
        alone: Vec<Type>,
        branches: &[Option<Branch>],
        joined: bool,
    ) -> Result<Type, Error> {
        let mut types = Vec::with_capacity(alone.len());
        for (one, branch) in alone.into_iter().zip(branches) {
            types.push(if joined && let Some(branch) = branch {
                let fields = self.fields(&branch.properties, &branch.required, &[])?;
                let rest = self.rest(branch.additional)?;
                let own = Type::Inline(Box::new(Shape::Struct(Struct { fields, rest })));
                if branch.secret { secret(own) } else { own }
            } else {
                one
            });
        }
        let sets: Option<Vec<&Vec<Constant>>> = types
            .iter()
            .map(|one| match one {
                Type::Enum(values) => Some(values),
                _ => None,
            })
            .collect();
        if let Some(sets) = sets {
            let mut values: Vec<Constant> = Vec::new();
            for value in sets.into_iter().flatten() {
                if !values.contains(value) {
                    values.push(value.clone());
                }
            }
            types = vec![Type::Enum(values)];
        }
        if types.len() == 1 {
            return Ok(types.pop().unwrap_or(Type::Any));
        }
        Ok(Type::Inline(Box::new(Shape::Untagged(types))))
    }

    /// The schema the option `id` of a union stands for: itself, or where
    /// it is only a `$ref`, the schema the reference reaches, followed for
    /// as long as each is only a `$ref`. A tagged union is often written as
    /// a `oneOf` of references to its variants, each of which holds the
    /// tag, and the tag is read in what they reach. It stops at a schema
    /// that says more beside its `$ref`, which reads as no object and so
    /// tags nothing; that schema is refused where it is read, in place by
    /// the option's own reading or, where it has a name, in its turn.
    ///
    /// A schema that reaches itself through references alone is refused
    /// as a cycle when it is read, so every chain ends. With it is said
    /// whether one of them is marked a secret, which each before it then is.
    fn through(&self, id: usize) -> (usize, bool) {
        let mut reached = id;
        let mut marked = false;
        while let Some(keywords) = self.schema.keywords(reached) {
            marked |= keywords.secret;
            let beside = keywords
                .present
                .iter()
                .any(|key| *key != "$ref" && SHAPING.contains(key));
            match keywords.reference {
                Some(reference) if !beside => reached = reference,
                _ => break,
            }
        }
        (reached, marked)
    }

    /// The string constant the schema `id` is, as `const` or a one-value
    /// `enum` writes it.
    fn constant(&self, id: usize) -> Option<String> {
        let keywords = self.schema.keywords(id)?;
        let value = match (&keywords.constant, &keywords.enumeration) {
            (Some(constant), _) => constant,
            (None, Some(values)) if values.len() == 1 => values.first()?,
            _ => return None,
        };
        match &value.value {
            Value::String(text) => Some(text.as_str().to_owned()),
            _ => None,
        }
    }

    /// The name every branch holds a string constant of its own under and
    /// requires, the first of the first branch's names that is, with each
    /// branch's constant: what tells the variants of a tagged union apart,
    /// which a constant two branches hold would not. Every branch reads as
    /// an object, since a variant is one.
    fn tag_of<'b>(&self, branches: &'b [Option<Branch>]) -> Option<Tagging<'b>> {
        let first = branches.first()?.as_ref()?;
        first.properties.iter().find_map(|(name, _)| {
            let variants = self.tagged_by(name, branches)?;
            Some(Tagging {
                tag: name.clone(),
                variants,
            })
        })
    }

    /// Each of `branches` with the string constant of its own it holds
    /// under `name` and requires, where each does.
    fn tagged_by<'b>(
        &self,
        name: &str,
        branches: &'b [Option<Branch>],
    ) -> Option<Vec<(&'b Branch, String)>> {
        let mut variants: Vec<(&Branch, String)> = Vec::with_capacity(branches.len());
        for branch in branches {
            let branch = branch.as_ref()?;
            if !branch.object || !branch.required.iter().any(|required| required == name) {
                return None;
            }
            let value = branch
                .properties
                .iter()
                .find(|(known, _)| known == name)
                .and_then(|(_, schema)| self.constant(*schema))?;
            if variants.iter().any(|(_, known)| *known == value) {
                return None;
            }
            variants.push((branch, value));
        }
        Some(variants)
    }
}

#[cfg(test)]
mod tests;
