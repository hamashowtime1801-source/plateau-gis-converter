use hashbrown::HashMap;
use indexmap::IndexMap;
use nusamai_citygml::{
    object::{Map, Value},
    schema,
    schema::{Schema, TypeDef},
};
use nusamai_plateau::Entity;

use crate::{pipeline::Feedback, transformer::Transform};

/// Transform to edit field names
///
/// The current implementation performs the following operations:
///
/// - Remove the namespace prefix from the field names (e.g., `"ns:foo"` -> `"foo"`)
/// - Rename the field names for Shapefile according to the dictionary (when the option is enabled)
/// - Rename the field names given the rules by the user
///
/// You may specify the rules in two ways:
/// - Exact match: Rename if the key matches exactly (e.g., `{"ns:foo": "bar"}`)
/// - General match: Rename for any namespace prefix (e.g., `{"*:foo": "bar"}`)
///   Note that the exact match takes precedence over the general match.
#[derive(Default, Clone)]
pub struct EditFieldNamesTransform {
    // Exact string match dictionary
    exact_rename_map: HashMap<String, String>,
    // general suffix match dictionary - the stored keys are the string after the prefix "*:"
    general_rename_map: HashMap<String, String>,
    // keys of the rules given by the user (used to report rules that match nothing)
    user_rule_keys: Vec<String>,
}

impl EditFieldNamesTransform {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_default_map_for_shape(&mut self) {
        const SHAPE_DICT: &str = include_str!("./shp_field_dict.json");
        let map: HashMap<String, String> =
            serde_json::from_str(SHAPE_DICT).expect("should be valid");
        // This applies to field names with any namespace prefix (general match)
        self.general_rename_map.extend(map);
        for value in self.general_rename_map.values() {
            if value.len() > 10 {
                panic!("The key length must be less than 10 characters: {value}");
            }
        }
    }

    pub fn extend_rename_map(&mut self, map: HashMap<String, String>) {
        self.user_rule_keys.extend(map.keys().cloned());
        self.user_rule_keys.sort();
        self.user_rule_keys.dedup();
        for (before, after) in map {
            if let Some(before_stripped) = before.strip_prefix("*:") {
                self.general_rename_map
                    .insert(before_stripped.into(), after);
            } else {
                self.exact_rename_map.insert(before, after);
            }
        }
    }
}

impl Transform for EditFieldNamesTransform {
    fn transform(&mut self, _feedback: &Feedback, mut entity: Entity, out: &mut Vec<Entity>) {
        self.edit_tree(&mut entity.root);
        out.push(entity);
    }

    fn transform_schema(&self, schema: &mut Schema) {
        for message in self.unmatched_rule_warnings(schema) {
            log::warn!("{message}");
        }

        let drain_to_new_attrs = |attrs: &mut schema::Map| {
            let mut new_attrs = IndexMap::default();
            for (key, mut value) in attrs.drain(..) {
                let new_name = self.rename(&key);
                value.original_name = Some(key.clone());
                new_attrs.insert(new_name.to_string(), value);
            }
            new_attrs
        };

        for ty in schema.types.values_mut() {
            match ty {
                TypeDef::Data(data) => {
                    data.attributes = drain_to_new_attrs(&mut data.attributes);
                }
                TypeDef::Feature(feat) => {
                    feat.attributes = drain_to_new_attrs(&mut feat.attributes);
                }
                TypeDef::Property(_) => continue,
            };
        }
    }
}

impl EditFieldNamesTransform {
    /// Returns warning messages for the user's rename rules that cannot match
    /// any attribute of the schema (e.g. a missing namespace prefix or a typo).
    ///
    /// A key without a namespace prefix may still match attributes that are not
    /// described in the schema (e.g. the contents of `gen:genericAttribute`),
    /// so such a key is reported only when it looks like a missing prefix.
    pub fn unmatched_rule_warnings(&self, schema: &Schema) -> Vec<String> {
        let mut names: Vec<&str> = Vec::new();
        let mut has_additional_attributes = false;
        for ty in schema.types.values() {
            let (attrs, additional) = match ty {
                TypeDef::Data(data) => (&data.attributes, data.additional_attributes),
                TypeDef::Feature(feat) => (&feat.attributes, feat.additional_attributes),
                TypeDef::Property(_) => continue,
            };
            has_additional_attributes |= additional;
            names.extend(attrs.keys().map(String::as_str));
        }
        let local_name = |name: &str| name.find(':').map(|pos| name[pos + 1..].to_string());

        let mut warnings = Vec::new();
        for key in &self.user_rule_keys {
            let matched = if let Some(stripped) = key.strip_prefix("*:") {
                names
                    .iter()
                    .any(|n| local_name(n).as_deref() == Some(stripped))
            } else {
                names.iter().any(|n| n == key)
            };
            if matched {
                continue;
            }

            if key.starts_with("*:") || key.contains(':') {
                warnings.push(format!(
                    "Rename rule \"{key}\" does not match any attribute and will have no effect"
                ));
            } else {
                let prefixed: Vec<&str> = names
                    .iter()
                    .copied()
                    .filter(|n| local_name(n).as_deref() == Some(key.as_str()))
                    .collect();
                if let Some(example) = prefixed.first() {
                    warnings.push(format!(
                        "Rename rule \"{key}\" does not match any attribute: attribute names have a namespace prefix. \
                         Did you mean \"*:{key}\" or \"{example}\"?"
                    ));
                } else if !has_additional_attributes {
                    warnings.push(format!(
                        "Rename rule \"{key}\" does not match any attribute and will have no effect"
                    ));
                }
            }
        }
        warnings
    }

    fn rename<'a>(&'a self, name: &'a str) -> &'a str {
        // Lookup and rename: exact match
        if let Some(new_key) = self.exact_rename_map.get(name) {
            return new_key.as_ref();
        }

        name.find(':')
            .map(|pos| {
                let key = &name[pos + 1..]; // remove the namespace prefix

                if let Some(new_key) = self.general_rename_map.get(key) {
                    return new_key.as_ref();
                }

                // If the namespace is removed, it will conflict with the global "id" column (= "gml:id").
                // Therefore, don't remove the namespace prefix
                if key == "id" {
                    return name;
                }

                key
            })
            .unwrap_or(name)
    }

    fn edit_tree(&self, value: &mut Value) {
        match value {
            Value::Object(obj) => {
                let mut new_attrs = Map::default();
                for (key, mut value) in obj.attributes.drain(..) {
                    self.edit_tree(&mut value);
                    let new_name = self.rename(&key);
                    new_attrs.insert(new_name.to_string(), value);
                }
                obj.attributes = new_attrs;
            }
            Value::Array(arr) => {
                for v in arr.iter_mut() {
                    self.edit_tree(v);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema_with(attrs: &[&str], additional_attributes: bool) -> Schema {
        let mut schema = Schema::default();
        let mut feature = schema::FeatureTypeDef {
            additional_attributes,
            ..Default::default()
        };
        for name in attrs {
            feature.attributes.insert(
                name.to_string(),
                schema::Attribute::new(schema::TypeRef::String),
            );
        }
        schema
            .types
            .insert("bldg:Building".into(), TypeDef::Feature(feature));
        schema
    }

    fn rules(keys: &[&str]) -> EditFieldNamesTransform {
        let mut transform = EditFieldNamesTransform::new();
        transform.extend_rename_map(
            keys.iter()
                .map(|k| (k.to_string(), "x".to_string()))
                .collect(),
        );
        transform
    }

    #[test]
    fn test_unmatched_rule_warnings() {
        let schema = schema_with(&["gml:name", "bldg:measuredHeight"], false);
        let transform = rules(&[
            "gml:name",            // exact match
            "*:measuredHeight",    // wildcard match
            "bldg:measuredHieght", // typo
            "*:noSuch",            // wildcard without match
            "name",                // missing namespace prefix
            "other",               // bare key, no additional attributes in the schema
        ]);
        let warnings = transform.unmatched_rule_warnings(&schema);
        let reported = |key: &str| {
            warnings
                .iter()
                .any(|w| w.starts_with(&format!("Rename rule \"{key}\" ")))
        };
        assert!(!reported("gml:name"));
        assert!(!reported("*:measuredHeight"));
        assert!(reported("bldg:measuredHieght"));
        assert!(reported("*:noSuch"));
        assert!(reported("name"));
        assert!(warnings
            .iter()
            .any(|w| w.contains("Did you mean \"*:name\" or \"gml:name\"?")));
        assert!(reported("other"));
        assert_eq!(warnings.len(), 4);
    }

    #[test]
    fn test_unmatched_rule_warnings_with_additional_attributes() {
        // e.g. gen:genericAttribute: its keys are not in the schema and have no prefix
        let schema = schema_with(&["gml:name"], true);
        let transform = rules(&["延床面積", "name"]);
        let warnings = transform.unmatched_rule_warnings(&schema);
        // a bare key may target a generic attribute, so it is not reported...
        assert!(!warnings.iter().any(|w| w.contains("\"延床面積\"")));
        // ...unless it looks like a missing namespace prefix
        assert!(warnings.iter().any(|w| w.contains("\"name\"")));
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn test_no_warnings_without_user_rules() {
        let schema = schema_with(&["gml:name"], false);
        let mut transform = EditFieldNamesTransform::new();
        transform.load_default_map_for_shape(); // built-in rules are never reported
        assert!(transform.unmatched_rule_warnings(&schema).is_empty());
    }

    #[test]
    fn test_rename() {
        let mut transform = EditFieldNamesTransform::new();
        let mut map = HashMap::new();

        map.insert("*:class".to_string(), "分類".to_string());
        map.insert("luse:class".to_string(), "土地利用区分".to_string());
        map.insert("wo_namespace".to_string(), "wo_namespace_new".to_string());
        transform.extend_rename_map(map);

        // In any case, namespace suffix is removed
        assert_eq!(transform.rename("namespace:foo"), "foo");

        // Rule written with specific namespace takes precedence
        assert_eq!(transform.rename("bldg:class"), "分類");
        assert_eq!(transform.rename("luse:class"), "土地利用区分");

        // When the input string has not namespace prefix
        assert_eq!(transform.rename("foo"), "foo");
        assert_eq!(transform.rename("wo_namespace"), "wo_namespace_new");
    }

    #[test]
    fn test_rename_invalid_wildcard() {
        let mut transform = EditFieldNamesTransform::new();
        let mut map = HashMap::new();
        // Only the keys with the prefix "*:" are regarded as wildcard
        map.insert("*use:class".to_string(), "土地利用区分".to_string());
        transform.extend_rename_map(map);

        assert_eq!(transform.rename("luse:class"), "class"); // not renamed
        assert_eq!(transform.rename("bldg:class"), "class");
        assert_eq!(transform.rename("*use:class"), "土地利用区分");
    }
}
