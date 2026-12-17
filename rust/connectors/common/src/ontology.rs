// SPDX-License-Identifier: Apache-2.0
//! Check a connector's mapping against the vendored ontology at boot. Core
//! sorts attributes itself, so only what it would refuse or could not govern
//! is checked: an entity type it does not declare, and a configured value
//! outside a closed vocabulary. Core does not inherit attributes, so a
//! vocabulary is read from the event's own entity type.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::Deserialize;

const ONTOLOGY_JSON: &str = include_str!("../../../../vendor/contract/ontology.json");

#[derive(Debug, Deserialize)]
struct Ontology {
    version: String,
    types: Vec<TypeDef>,
}

#[derive(Debug, Deserialize)]
struct TypeDef {
    id: String,
    #[serde(default)]
    attributes: Vec<AttrDef>,
}

#[derive(Debug, Deserialize, Clone)]
struct AttrDef {
    name: String,
    #[serde(default)]
    unit: Option<String>,
    #[serde(default)]
    values: Option<Vec<String>>,
}

/// What a connector proposes to emit on one entity type. A connector that
/// emits several types declares each.
#[derive(Debug, Default)]
pub struct Declared {
    /// A `mim:` type; an `x:` vendor type is the operator's and passes.
    pub entity_type: String,
    /// Attribute values fixed at config time. One attribute may appear with
    /// several values, and each is checked.
    pub fixed_values: Vec<(String, String)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    UnknownEntityType {
        name: String,
        closest: Option<String>,
    },
    NotInVocabulary {
        attribute: String,
        value: String,
        allowed: Vec<String>,
    },
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::UnknownEntityType { name, closest } => {
                write!(f, "entity_type {name:?} is not in the ontology")?;
                if let Some(c) = closest {
                    write!(f, " (did you mean {c:?}?)")?;
                }
                Ok(())
            }
            Fault::NotInVocabulary {
                attribute,
                value,
                allowed,
            } => write!(
                f,
                "{attribute} = {value:?} is not one of {}; values are case-sensitive",
                allowed.join(", ")
            ),
        }
    }
}

fn load() -> Ontology {
    serde_json::from_str(ONTOLOGY_JSON).expect("vendored ontology is valid JSON")
}

/// The ontology's version and type names, parsed once for the per-event check.
struct Index {
    version: String,
    types: BTreeSet<String>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let ont = load();
        Index {
            version: ont.version,
            types: ont.types.into_iter().map(|t| t.id).collect(),
        }
    })
}

/// Whether `entity_type` is outside the vendored contract (`x:acme:radar-hit`,
/// `sapient:detection`), so the operator's registration with Core governs it.
pub fn operator_namespace(entity_type: &str) -> bool {
    !entity_type.starts_with("mim:")
}

/// Whether the ontology declares `entity_type`. An operator-namespace type
/// counts as known.
pub fn knows_type(entity_type: &str) -> bool {
    operator_namespace(entity_type) || index().types.contains(entity_type)
}

pub fn version() -> &'static str {
    &index().version
}

/// Case-insensitive match, which catches `mim:Aircraft` for `mim:aircraft`.
fn closest<'a, S: AsRef<str> + 'a>(
    needle: &str,
    hay: impl Iterator<Item = &'a S>,
) -> Option<String> {
    let lower = needle.to_ascii_lowercase();
    hay.map(AsRef::as_ref)
        .find(|c| c.to_ascii_lowercase() == lower)
        .map(str::to_string)
}

/// Every fault in a declared mapping, so one restart shows them all.
pub fn check(declared: &Declared) -> Vec<Fault> {
    let ont = load();
    let by_id: BTreeMap<&str, &TypeDef> = ont.types.iter().map(|t| (t.id.as_str(), t)).collect();
    let mut faults = Vec::new();

    if declared.entity_type.starts_with("x:") {
        return faults;
    }
    let Some(def) = by_id.get(declared.entity_type.as_str()) else {
        let all: Vec<String> = ont.types.iter().map(|t| t.id.clone()).collect();
        faults.push(Fault::UnknownEntityType {
            name: declared.entity_type.clone(),
            closest: closest(&declared.entity_type, all.iter()),
        });
        // Without the type there is no vocabulary to read.
        return faults;
    };

    let allowed: BTreeMap<&str, &AttrDef> = def
        .attributes
        .iter()
        .map(|a| (a.name.as_str(), a))
        .collect();

    for (name, value) in &declared.fixed_values {
        if let Some(def) = allowed.get(name.as_str()) {
            if let Some(values) = &def.values {
                if !values.contains(value) {
                    faults.push(Fault::NotInVocabulary {
                        attribute: name.clone(),
                        value: value.clone(),
                        allowed: values.clone(),
                    });
                }
            }
        }
    }

    faults
}

/// Check and refuse to start on any fault.
pub fn enforce(declared: &Declared) -> anyhow::Result<()> {
    let faults = check(declared);
    if faults.is_empty() {
        tracing::info!(
            ontology = version(),
            "mapping validated against the ontology"
        );
        return Ok(());
    }
    for f in &faults {
        tracing::error!(fault = %f, "mapping fault");
    }
    anyhow::bail!(
        "{} mapping fault(s) against ontology {}: Core would refuse these events or \
         not govern the values, so the connector is refusing to start",
        faults.len(),
        version()
    )
}

/// The unit the ontology declares for an attribute.
pub fn unit_of(attribute: &str) -> Option<String> {
    load()
        .types
        .iter()
        .flat_map(|t| t.attributes.iter())
        .find(|a| a.name == attribute)
        .and_then(|a| a.unit.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(ty: &str, fixed: &[(&str, &str)]) -> Declared {
        Declared {
            entity_type: ty.to_string(),
            fixed_values: fixed
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    #[test]
    fn a_known_type_and_value_pass() {
        assert!(check(&d("mim:aircraft", &[("hostility", "Friend")])).is_empty());
    }

    #[test]
    fn invented_entity_type_is_caught() {
        let f = check(&d("mim:banana", &[]));
        assert!(
            matches!(f.as_slice(), [Fault::UnknownEntityType { name, .. }] if name == "mim:banana")
        );
        assert!(!knows_type("mim:banana"));
        assert!(knows_type("mim:aircraft"));
        assert!(knows_type("x:acme:radar-hit"));
    }

    #[test]
    fn type_case_error_suggests_the_real_type() {
        let f = check(&d("mim:Aircraft", &[]));
        match f.as_slice() {
            [Fault::UnknownEntityType { closest, .. }] => {
                assert_eq!(closest.as_deref(), Some("mim:aircraft"))
            }
            other => panic!("expected a suggestion, got {other:?}"),
        }
    }

    #[test]
    fn lowercase_hostility_is_a_vocabulary_fault() {
        let f = check(&d("mim:aircraft", &[("hostility", "friendly")]));
        match f.as_slice() {
            [Fault::NotInVocabulary { value, allowed, .. }] => {
                assert_eq!(value, "friendly");
                assert!(allowed.contains(&"Friend".to_string()));
            }
            other => panic!("expected a vocabulary fault, got {other:?}"),
        }
    }

    #[test]
    fn a_value_for_an_attribute_the_type_does_not_declare_passes() {
        assert!(
            check(&d("mim:vessel", &[("environment", "nonsense")])).is_empty(),
            "Core moves an undeclared attribute to metadata unchecked"
        );
    }

    #[test]
    fn vendor_namespace_is_not_checked() {
        assert!(check(&d("x:acme:radar-hit", &[("hostility", "friendly")])).is_empty());
    }

    #[test]
    fn every_fault_is_reported_at_once() {
        let f = check(&d(
            "mim:aircraft",
            &[("hostility", "friendly"), ("hostility", "foe")],
        ));
        assert_eq!(f.len(), 2, "one restart should show every fault");
    }

    #[test]
    fn declared_unit_is_available() {
        assert_eq!(unit_of("speed").as_deref(), Some("m/s"));
        assert!(version().starts_with("mim-5.3-conformant-"));
    }
}
