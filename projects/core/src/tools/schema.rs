//! Argument schemas. Built-in tools derive theirs from the type they parse, so the schema
//! the model reads and the parser cannot drift apart. Every call is checked against the
//! schema before the tool runs; a wrong call comes back to the model as a format error
//! it can fix in the same turn.

use anyhow::{Context, Result};
use jsonschema::Validator;
use schemars::{JsonSchema, generate::SchemaSettings};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;

/// Problems listed per call; the first few are enough to fix a call.
const MAX_PROBLEMS: usize = 5;
/// The schema is quoted back only while it is short; the tool list has it anyway.
const MAX_QUOTED_SCHEMA: usize = 2048;

/// Strict on purpose: a misspelled field is reported to the model instead of ignored.
pub fn parse_arguments<T: DeserializeOwned>(arguments: Value) -> Result<T> {
    serde_json::from_value(arguments).context("invalid arguments")
}

/// The optional `description` argument of a tool a person watches run: the model says
/// what the call does, and every client shows it as the live status and on the step
/// (`dusk_protocol::tools::call_description`). The tool itself never reads it.
#[derive(Deserialize, JsonSchema)]
#[schemars(
    description = "Always give it; the user reads it while the call runs: what the call does in 5-10 words, present tense, such as \"Find where sessions are created\"."
)]
pub struct CallDescription(#[allow(dead_code)] String);

/// The arguments schema of `T`, as providers accept it: one object at the top, every
/// subschema inline, no meta keys. An absent optional field is just not required.
pub fn of<T: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft2020_12().with(|settings| {
        settings.inline_subschemas = true;
        settings.meta_schema = None;
    });
    let mut schema = settings.into_generator().root_schema_for::<T>().to_value();
    simplify(&mut schema);
    if let Some(object) = schema.as_object_mut() {
        object.remove("title");
        // Doc comments on the type are for this code, not for the model.
        object.remove("description");
    }
    schema
}

/// `Option` fields allow null; models only need to leave them out, and some providers
/// reject a list of types. The width schemars names for an integer (`"format": "uint64"`)
/// is no JSON Schema format and says nothing `minimum` does not; every request carries it.
fn simplify(schema: &mut Value) {
    match schema {
        Value::Object(object) => {
            if let Some(Value::Array(types)) = object.get_mut("type") {
                types.retain(|kind| kind != "null");
                if let [only] = types.as_slice() {
                    let only = only.clone();
                    object.insert("type".into(), only);
                }
            }
            let kind = object
                .get("type")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if let (Some(kind), Some(Value::Array(choices))) = (&kind, object.get_mut("enum"))
                && kind != "null"
            {
                choices.retain(|choice| !choice.is_null());
            }
            if matches!(kind.as_deref(), Some("integer" | "number"))
                && object.get("format").is_some_and(Value::is_string)
            {
                object.remove("format");
            }
            if let Some(Value::Array(choices)) = object.get("anyOf") {
                let kept: Vec<Value> = choices
                    .iter()
                    .filter(|choice| choice.get("type").is_none_or(|kind| kind != "null"))
                    .cloned()
                    .collect();
                if let [only] = kept.as_slice() {
                    let only = only.clone();
                    object.remove("anyOf");
                    // The field's own doc says what it is for; the type's doc only
                    // fills in when the field has none.
                    if let Value::Object(only) = only {
                        for (key, value) in only {
                            object.entry(key).or_insert(value);
                        }
                    }
                }
            }
            object.values_mut().for_each(simplify);
        }
        Value::Array(items) => items.iter_mut().for_each(simplify),
        _ => {}
    }
}

/// A compiled schema. A server's schema that does not compile checks nothing: the server
/// still validates its own input.
pub struct Check(Option<Validator>);

impl Check {
    pub fn new(schema: &Value) -> Self {
        match Validator::new(schema) {
            Ok(validator) => Self(Some(validator)),
            Err(error) => {
                tracing::warn!("tool schema does not compile, calls are not checked: {error}");
                Self(None)
            }
        }
    }

    /// What is wrong with `arguments`, written so the model can correct the call.
    /// Values are masked: they may be long or quote files.
    pub fn problems(&self, tool: &str, schema: &Value, arguments: &Value) -> Option<String> {
        let validator = self.0.as_ref()?;
        let problems: Vec<String> = validator
            .iter_errors(arguments)
            .take(MAX_PROBLEMS)
            .map(|error| {
                let at = match error.instance_path().as_str() {
                    "" => "arguments".to_owned(),
                    path => path.to_owned(),
                };
                format!("- {at}: {}", error.masked())
            })
            .collect();
        if problems.is_empty() {
            return None;
        }
        let mut text = format!(
            "invalid arguments for {tool}, nothing was done:\n{}\n",
            problems.join("\n")
        );
        let schema = schema.to_string();
        if schema.len() <= MAX_QUOTED_SCHEMA {
            text.push_str(&format!("The arguments must match: {schema}\n"));
        }
        text.push_str(&format!("Fix the arguments and call {tool} again."));
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;

    #[derive(Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Example {
        /// The file.
        path: String,
        limit: Option<u32>,
        #[serde(default)]
        items: Vec<String>,
        kind: Option<Kind>,
    }

    #[derive(Deserialize, JsonSchema)]
    #[allow(dead_code)]
    enum Kind {
        A,
        B,
    }

    #[derive(Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Described {
        path: String,
        description: Option<CallDescription>,
    }

    /// The description is one optional string, told to the model, that a call may carry
    /// or leave out; nothing else about the call changes.
    #[test]
    fn a_call_description_is_an_optional_string() {
        let schema = of::<Described>();
        assert_eq!(schema["required"], json!(["path"]));
        let property = &schema["properties"]["description"];
        assert_eq!(property["type"], "string", "{property}");
        let told = property["description"].as_str().unwrap_or_default();
        assert!(told.contains("5-10 words"), "{property}");
        let check = Check::new(&schema);
        for call in [
            json!({ "path": "a" }),
            json!({ "path": "a", "description": "Read the config" }),
        ] {
            assert!(check.problems("t", &schema, &call).is_none(), "{call}");
            assert!(parse_arguments::<Described>(call).is_ok());
        }
        let wrong = json!({ "path": "a", "description": 3 });
        assert!(check.problems("t", &schema, &wrong).is_some());
    }

    /// The type's doc is for this code; a field's doc is what the model is told.
    #[derive(Deserialize, JsonSchema)]
    #[allow(dead_code)]
    enum Documented {
        A,
        B,
    }

    #[derive(Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct WithDocs {
        /// What this field picks.
        chosen: Option<Documented>,
        plain: Option<Documented>,
    }

    #[test]
    fn an_optional_field_keeps_its_own_doc_over_its_type() {
        let schema = of::<WithDocs>();
        let chosen = &schema["properties"]["chosen"];
        assert_eq!(chosen["description"], "What this field picks.", "{chosen}");
        assert_eq!(chosen["enum"], json!(["A", "B"]), "{chosen}");
        let plain = &schema["properties"]["plain"];
        let told = plain["description"].as_str().unwrap_or_default();
        assert!(told.starts_with("The type's doc"), "{plain}");
    }

    #[test]
    fn a_wrong_call_says_where_and_what() {
        let schema = of::<Example>();
        assert_eq!(schema["type"], "object");
        assert_eq!(schema["required"], json!(["path"]));
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["properties"]["limit"]["type"], "integer");
        assert_eq!(schema["properties"]["limit"]["minimum"], 0);
        assert!(schema["properties"]["limit"].get("format").is_none());
        assert_eq!(schema["properties"]["kind"]["enum"], json!(["A", "B"]));
        let check = Check::new(&schema);
        let good = json!({ "path": "a", "items": ["x"] });
        assert!(check.problems("t", &schema, &good).is_none());
        let wrong = json!({ "path": "a", "items": [{ "text": "x" }], "extra": 1 });
        let problems = check.problems("t", &schema, &wrong).unwrap();
        assert!(problems.contains("/items/0"), "{problems}");
        assert!(problems.contains("extra"), "{problems}");
        assert!(problems.ends_with("call t again."), "{problems}");
    }
}
