use std::io::Read;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use mere::dataset::View;
use mere::formats::parse::parse_turtle;
use mere::profile::{lens::SelectionRecord, load::Limits};
use oxrdf::{Graph, Triple};

use super::schema;
use mere::rules::ValidatedRuleSet;

const MAX_SHAPES_BYTES: u64 = 128 * 1024;

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub(super) enum StoredShapes {
    ShEx {
        shex: String,
        json: bool,
        base: String,
        map: String,
        map_base: String,
    },
    Pack {
        #[serde(default)]
        greatest: bool,
        canonical_pack: String,
        selection: String,
        shape: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interpretation: Option<Interpretation>,
    },
    Turtle {
        #[serde(default)]
        greatest: bool,
        text: String,
        base: String,
    },
}

pub(super) struct CheckedShapes {
    pub shex: Option<(mere_shex::CompiledSchema, mere_shex::ShapeMap)>,
    pub graph: Graph,
    pub pack_label: Option<String>,
    pub rules: Option<ValidatedRuleSet>,
    pub schema: Vec<schema::Stored>,
}

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "version", deny_unknown_fields)]
pub(super) enum Interpretation {
    #[serde(rename = "1")]
    Rdfs {
        digest: String,
        schema: Vec<schema::Stored>,
    },
}

impl StoredShapes {
    pub(super) fn label(&self) -> String {
        let label: String = match self {
            Self::ShEx { json, .. } => if *json { "ShExJ + map" } else { "ShExC + map" }.into(),
            Self::Turtle { base, .. } => {
                let name = url::Url::parse(base).ok().and_then(|url| {
                    url.path_segments()
                        .and_then(|mut segments| segments.next_back())
                        .map(str::to_owned)
                });
                format!(
                    "Turtle {}",
                    name.filter(|name| !name.is_empty())
                        .unwrap_or_else(|| "shapes".into())
                )
            },
            Self::Pack { shape, .. } => format!("Shape {shape}"),
        };
        if self.recursion() == mere_shacl::Recursion::Greatest {
            format!("{label} · greatest fixed point")
        } else {
            label
        }
    }

    pub(super) fn recursion(&self) -> mere_shacl::Recursion {
        match self {
            Self::Pack { greatest: true, .. } | Self::Turtle { greatest: true, .. } => {
                mere_shacl::Recursion::Greatest
            },
            _ => mere_shacl::Recursion::Least,
        }
    }

    pub(super) fn set_recursion(&mut self, mode: mere_shacl::Recursion) -> Result<(), String> {
        match self {
            Self::Pack { greatest, .. } | Self::Turtle { greatest, .. } => {
                *greatest = mode == mere_shacl::Recursion::Greatest;
                Ok(())
            },
            Self::ShEx { .. } => Err("ShEx has its own recursion semantics.".into()),
        }
    }

    pub(super) fn read_shex(schema: &Path, map: &Path) -> Result<(Self, CheckedShapes), String> {
        let read = |path: &Path, description: &str| -> Result<(String, String), String> {
            let bytes = read_file(path, MAX_SHAPES_BYTES, description)?;
            let text =
                String::from_utf8(bytes).map_err(|_| format!("{description} is not UTF-8."))?;
            let base = url::Url::from_file_path(path).map_err(|_| "Choose an absolute path.")?;
            Ok((text, base.to_string()))
        };
        let json = schema
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|v| v.eq_ignore_ascii_case("shexj") || v.eq_ignore_ascii_case("json"));
        let (shex, base) = read(schema, "ShEx schema")?;
        let (map, map_base) = read(map, "ShEx shape map")?;
        let shapes = Self::ShEx {
            shex,
            base,
            json,
            map,
            map_base,
        };
        let checked = shapes.check()?;
        Ok((shapes, checked))
    }

    pub(super) fn read_turtle(path: &Path) -> Result<(Self, CheckedShapes), String> {
        let bytes = read_file(path, MAX_SHAPES_BYTES, "Turtle shapes file")?;
        let text = String::from_utf8(bytes).map_err(|_| "The Turtle shapes file is not UTF-8.")?;
        let base = url::Url::from_file_path(path)
            .map_err(|_| "The shapes file needs an absolute path.")?
            .to_string();
        let shapes = Self::Turtle {
            text,
            base,
            greatest: false,
        };
        let checked = shapes.check()?;
        Ok((shapes, checked))
    }

    pub(super) fn read_pack(
        path: &Path,
        schema: Vec<schema::Stored>,
    ) -> Result<(Self, CheckedShapes), String> {
        let limits = Limits::default();
        let bytes = read_file(path, limits.max_pack_bytes as u64, "shape pack")?;
        let (profile, rules) = load_rule_pack(&bytes, &limits)?;
        if rules.is_none() && !schema.is_empty() {
            return Err(
                "The chosen lens must enable RDFS before it can use schema sources.".into(),
            );
        }
        let mut shapes = profile.shapes();
        let selected = shapes.next().ok_or("The pack's lens selects no shapes.")?;
        if shapes.next().is_some() {
            return Err("Choose a pack whose lens selects one shapes graph.".into());
        }
        Ok((
            Self::Pack {
                greatest: false,
                canonical_pack: STANDARD.encode(&bytes),
                selection: selection_identity(profile.selection())?,
                shape: selected.iri().to_owned(),
                interpretation: rules.as_ref().map(|rules| Interpretation::Rdfs {
                    digest: rule_identity(rules),
                    schema: schema.clone(),
                }),
            },
            checked_pack(&profile, selected, rules, schema),
        ))
    }

    pub(super) fn check(&self) -> Result<CheckedShapes, String> {
        match self {
            Self::ShEx {
                shex,
                base,
                json,
                map,
                map_base,
            } => {
                use mere_shex::{CompiledSchema, Parts, Schema, SchemaFormat};
                if shex.len().max(map.len()) as u64 > MAX_SHAPES_BYTES {
                    return Err("The schema or shape map exceeds 128 KiB.".into());
                }
                let format = if *json {
                    SchemaFormat::ShExJ
                } else {
                    SchemaFormat::ShExC
                };
                let address =
                    |iri: &str| oxrdf::NamedNode::new(iri.to_owned()).map_err(|e| e.to_string());
                let schema =
                    Schema::parse(shex, format, address(base)?).map_err(|e| e.to_string())?;
                let compiled =
                    CompiledSchema::new(&schema, Parts::default()).map_err(|e| e.to_string())?;
                let map = compiled
                    .shape_map(map, &[], Some(&address(map_base)?))
                    .map_err(|e| e.to_string())?;
                Ok(CheckedShapes {
                    shex: Some((compiled, map)),
                    graph: Graph::new(),
                    rules: None,
                    pack_label: Some(self.label()),
                    schema: Vec::new(),
                })
            },
            Self::Turtle { text, base, .. } => {
                if text.len() as u64 > MAX_SHAPES_BYTES {
                    return Err("The shapes file exceeds the 128 KiB limit.".into());
                }
                let shapes = parse_turtle(text, Some(base))
                    .map_err(|error| format!("Could not interpret the Turtle shapes: {error}"))?;
                Ok(CheckedShapes {
                    shex: None,
                    graph: shapes
                        .quads(View::Live)
                        .map(|quad| Triple::new(quad.subject, quad.predicate, quad.object))
                        .collect(),
                    pack_label: None,
                    rules: None,
                    schema: Vec::new(),
                })
            },
            Self::Pack {
                canonical_pack,
                selection,
                shape,
                interpretation,
                ..
            } => {
                let limits = Limits::default();
                if canonical_pack.len() > 4 * limits.max_pack_bytes.div_ceil(3) {
                    return Err("The saved shape pack exceeds its size limit.".into());
                }
                let bytes = STANDARD
                    .decode(canonical_pack)
                    .map_err(|_| "The saved shape pack encoding is invalid.")?;
                // The selected RDFS version may be implicit in the original lens.
                // Re-admit the whole saved record, including its earlier embedded pin.
                if selection.len() > 4 * limits.max_pack_bytes.div_ceil(3) {
                    return Err("The saved shape pack selection exceeds its size limit.".into());
                }
                let expected = STANDARD
                    .decode(selection)
                    .map_err(|_| "The saved shape pack selection encoding is invalid.")?;
                let selected = mere::profile::load::reopen_local_selection(
                    &bytes,
                    &expected,
                    interpretation.is_some(),
                    &limits,
                )
                .map_err(|error| match error {
                    mere::profile::load::LoadRefusal::DigestMismatch { .. } => {
                        "The shapes or rules do not match the saved version.".to_owned()
                    },
                    other => mere_shacl::ShapeLoadError::Load(other).to_string(),
                })?;
                let loaded = mere_shacl::RuleShapeProfile::try_from(selected).map_err(|error| {
                    format!("Could not interpret the saved shape pack: {error}")
                })?;
                let profile = loaded.shapes;
                let (rules, schema) = match interpretation {
                    None => (None, Vec::new()),
                    Some(Interpretation::Rdfs { digest, schema }) => {
                        let rules = loaded
                            .rules
                            .into_iter()
                            .find(|set| set.iri == mere::profile::rdfs::RDFS_RULE_SET)
                            .map(|set| set.set)
                            .filter(|rules| rule_identity(rules) == *digest)
                            .ok_or("The saved RDFS rule digest has changed.")?;
                        (Some(rules), schema.clone())
                    },
                };
                profile
                    .shape(shape)
                    .map(|shape| checked_pack(&profile, shape, rules, schema))
                    .ok_or_else(|| "The saved shape pack no longer selects those shapes.".into())
            },
        }
    }
}

fn selection_identity(selection: &SelectionRecord) -> Result<String, String> {
    selection
        .to_canonical()
        .map(|bytes| STANDARD.encode(bytes))
        .map_err(|error| format!("Could not encode the shape pack selection: {error}"))
}

fn checked_pack(
    profile: &mere_shacl::ShapeProfile,
    shape: &mere_shacl::PackedShape,
    rules: Option<ValidatedRuleSet>,
    schema: Vec<schema::Stored>,
) -> CheckedShapes {
    let pin = &profile.selection().lens;
    CheckedShapes {
        shex: None,
        graph: shape.graph().clone(),
        pack_label: Some(format!(
            "Shape pack {} {}{}",
            pin.id,
            pin.version,
            if rules.is_some() { " · RDFS" } else { "" }
        )),
        rules,
        schema,
    }
}

fn rule_identity(rules: &ValidatedRuleSet) -> String {
    STANDARD.encode(rules.digest().0.to_multihash_bytes())
}

fn load_rule_pack(
    bytes: &[u8],
    limits: &Limits,
) -> Result<(mere_shacl::ShapeProfile, Option<ValidatedRuleSet>), String> {
    let shape_profile = load_pack(bytes, limits)?;
    if !shape_profile.profile().lens.entail.rdfs {
        return Ok((shape_profile, None));
    }
    let profile = mere_shacl::RuleShapeProfile::load_local(bytes, limits)
        .map_err(|error| format!("Could not admit the rule and shape pack: {error}"))?;
    let rules = profile
        .rules
        .into_iter()
        .find(|set| set.iri == mere::profile::rdfs::RDFS_RULE_SET)
        .ok_or("The lens requested RDFS but its first-party rules are unavailable.")?
        .set;
    Ok((profile.shapes, Some(rules)))
}

fn load_pack(bytes: &[u8], limits: &Limits) -> Result<mere_shacl::ShapeProfile, String> {
    mere_shacl::load_local_shape_pack(bytes, limits)
        .map_err(|error| format!("Could not admit the shape pack: {error}"))
}

pub(super) fn read_file(path: &Path, limit: u64, description: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("Could not read the {description}: {error}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("The {description} exceeds its size limit."));
    }
    Ok(bytes)
}
