//! Versioned meal recognition shared by all native hosts. Model responses are
//! untrusted estimates; catalog values and consumed amounts are computed here.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

use crate::{
    catalog,
    nutrition::{
        Confidence, ExtraNutrients, Food, FoodSource, MAX_FOODS_PER_MEAL, Nutrients, clean_name,
        valid_grams,
    },
};

pub const MAX_ANSWER_BYTES: usize = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    pub fn from_language(language: &str) -> Self {
        if language
            .split(['-', '_'])
            .next()
            .is_some_and(|part| part.eq_ignore_ascii_case("zh"))
        {
            Self::Zh
        } else {
            Self::En
        }
    }
}

pub fn response_schema() -> Value {
    let nutrient = json!({"type":"number","minimum":0,"maximum":100});
    // Optional values are required-but-nullable: strict providers demand
    // every property be listed, and null is how the model says unknown.
    let maybe = json!({"anyOf":[nutrient,{"type":"null"}]});
    let sodium_mg =
        json!({"anyOf":[{"type":"number","minimum":0,"maximum":40000},{"type":"null"}]});
    json!({
        "type":"object","additionalProperties":false,"required":["title","foods"],
        "properties":{
            "title":{"type":"string"},
            "foods":{"type":"array","items":{
                "type":"object","additionalProperties":false,
                "required":["name","grams","per_100g","catalog_id","confidence"],
                "properties":{
                    "name":{"type":"string"},
                    "grams":{"type":"number","exclusiveMinimum":0,"maximum":5000},
                    "per_100g":{"type":"object","additionalProperties":false,
                        "required":["kcal","protein","carbs","fat","fiber","sugars","sat_fat","sodium_mg"],
                        "properties":{"kcal":{"type":"number","minimum":0,"maximum":900},
                            "protein":nutrient,"carbs":nutrient,"fat":nutrient,
                            "fiber":maybe,"sugars":maybe,"sat_fat":maybe,"sodium_mg":sodium_mg}},
                    "catalog_id":{"anyOf":[{"type":"string"},{"type":"null"}]},
                    "confidence":{"type":"string","enum":["high","medium","low"]}
                }
            }}
        }
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recognition {
    pub title: Option<String>,
    pub foods: Vec<Food>,
    /// Kept in the editable draft so a host can display this consistently.
    /// Strict validation never silently drops a food.
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MealEstimate {
    pub recognition: Recognition,
    pub model: String,
    pub prompt_version: String,
    /// Only provider identity, token counts, and terminal reason; never raw
    /// response blocks, photos, prompts, reasoning, or credentials.
    pub diagnostics: Value,
}

impl MealEstimate {
    /// Host-neutral primitive JSON for the Flutter bridge. The source is
    /// assigned here after catalog validation rather than trusted from a model.
    pub fn adapter_json(&self) -> Value {
        let foods: Vec<Value> = self
            .recognition
            .foods
            .iter()
            .map(|food| {
                let (source, catalog_id) = match &food.source {
                    FoodSource::Catalog { fdc_id } => {
                        (format!("USDA FDC {fdc_id}"), Some(fdc_id.as_str()))
                    }
                    FoodSource::Estimate => ("model_estimate".to_owned(), None),
                    FoodSource::ExtensionEstimate => ("extension_estimate".to_owned(), None),
                    FoodSource::Manual => ("manual".to_owned(), None),
                };
                json!({"name":food.name,"grams":food.grams,"per_100g":food.per_100g,
                "source":source,"catalog_id":catalog_id,"confidence":food.confidence,
                "estimated_grams":food.estimated_grams,"nutrients":food.amount()})
            })
            .collect();
        json!({"foods":foods,"model":self.model,"prompt_version":self.prompt_version,
            "title":self.recognition.title,"skipped":self.recognition.skipped,
            "provider":self.diagnostics.get("provider"),"usage":self.diagnostics.get("usage"),
            "finish_reason":self.diagnostics.get("finish_reason")})
    }
}

/// The optional extras the model kept in a per-100 g object: fibre, sugars
/// and saturated fat in grams, sodium in mg (converted to grams here). A
/// null is unknown; any known value makes the whole extra known, with the
/// rest of it 0. Validation against the core nutrients happens in
/// [`Nutrients::is_valid_per_100g`], so nonsense fails closed.
fn extras_from(per_100g: &Value) -> Option<ExtraNutrients> {
    let grams = |key: &str| {
        per_100g
            .get(key)
            .and_then(Value::as_f64)
            .filter(|g| g.is_finite())
    };
    let fiber = grams("fiber");
    let sugars = grams("sugars");
    let sat_fat = grams("sat_fat");
    let sodium = grams("sodium_mg").map(|mg| mg / 1000.0);
    if fiber.is_none() && sugars.is_none() && sat_fat.is_none() && sodium.is_none() {
        return None;
    }
    Some(ExtraNutrients {
        fiber: fiber.unwrap_or(0.0),
        sugars: sugars.unwrap_or(0.0),
        sodium: sodium.unwrap_or(0.0),
        sat_fat: sat_fat.unwrap_or(0.0),
    })
}

#[derive(Debug, Error)]
pub enum RecognitionError {
    #[error("The model did not return a JSON object")]
    NoJson,
    #[error("The meal response has an invalid shape or values")]
    Malformed,
    #[error("The response contains an unknown catalog id")]
    UnknownCatalog,
    #[error("The response contains too many foods")]
    TooManyFoods,
    #[error("The model response was truncated")]
    Truncated,
    #[error("The model refused recognition")]
    Refused,
}

/// Strict JSON parsing; no extraction from prose, silent catalog substitution,
/// truncation of a food list, or omission of malformed foods.
pub fn parse_recognition(
    answer: &str,
    next_id: &mut dyn FnMut() -> u64,
) -> Result<Recognition, RecognitionError> {
    if answer.len() > MAX_ANSWER_BYTES {
        return Err(RecognitionError::Malformed);
    }
    let value: Value = serde_json::from_str(answer).map_err(|_| RecognitionError::NoJson)?;
    let items = value
        .get("foods")
        .and_then(Value::as_array)
        .ok_or(RecognitionError::Malformed)?;
    if items.len() > MAX_FOODS_PER_MEAL {
        return Err(RecognitionError::TooManyFoods);
    }
    let title = match value.get("title") {
        Some(Value::String(title)) => {
            Some(title.trim().chars().take(80).collect::<String>()).filter(|s| !s.is_empty())
        }
        None | Some(Value::Null) => None,
        _ => return Err(RecognitionError::Malformed),
    };
    let mut foods = Vec::with_capacity(items.len());
    for item in items {
        let name = clean_name(
            item.get("name")
                .and_then(Value::as_str)
                .ok_or(RecognitionError::Malformed)?,
        );
        let grams = item
            .get("grams")
            .and_then(Value::as_f64)
            .ok_or(RecognitionError::Malformed)?;
        if name.is_empty() || !valid_grams(grams) {
            return Err(RecognitionError::Malformed);
        }
        let catalog_id = match item.get("catalog_id") {
            None | Some(Value::Null) => None,
            Some(Value::String(id)) => Some(id.as_str()),
            _ => return Err(RecognitionError::Malformed),
        };
        let (per_100g, source) = if let Some(id) = catalog_id {
            let entry = catalog::by_id(id).ok_or(RecognitionError::UnknownCatalog)?;
            (
                entry.per_100g,
                FoodSource::Catalog {
                    fdc_id: entry.id.to_owned(),
                },
            )
        } else {
            let per_100g = item
                .get("per_100g")
                .cloned()
                .ok_or(RecognitionError::Malformed)?;
            let mut nutrients: Nutrients = serde_json::from_value(per_100g.clone())
                .map_err(|_| RecognitionError::Malformed)?;
            nutrients.extra = extras_from(&per_100g);
            (nutrients, FoodSource::Estimate)
        };
        if !per_100g.is_valid_per_100g() {
            return Err(RecognitionError::Malformed);
        }
        let confidence = match item.get("confidence") {
            None | Some(Value::Null) => None,
            Some(Value::String(confidence)) => {
                Some(Confidence::parse(confidence).ok_or(RecognitionError::Malformed)?)
            }
            _ => return Err(RecognitionError::Malformed),
        };
        foods.push(Food {
            id: next_id(),
            name,
            grams,
            per_100g,
            source,
            confidence,
            estimated_grams: Some(grams),
        });
    }
    Ok(Recognition {
        title,
        foods,
        skipped: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(value: Value) -> Result<Recognition, RecognitionError> {
        let mut id = 0;
        parse_recognition(&value.to_string(), &mut || {
            id += 1;
            id
        })
    }

    fn item() -> Value {
        json!({"name":"Rice","grams":150,"per_100g":{"kcal":9999,"protein":9999,"carbs":9999,"fat":9999},"catalog_id":"168878","confidence":"medium"})
    }

    #[test]
    fn catalog_is_authoritative_and_amount_is_computed() {
        let recognition = parse(json!({"title":"Rice","foods":[item()]})).unwrap();
        let rice = &recognition.foods[0];
        assert_eq!(rice.per_100g.kcal, 130.0);
        assert_eq!(rice.amount().kcal, 195.0);
        assert_eq!(rice.estimated_grams, Some(150.0));
    }

    #[test]
    fn unknown_ids_and_invalid_portions_fail_closed() {
        let mut unknown = item();
        unknown["catalog_id"] = json!("made-up");
        assert!(matches!(
            parse(json!({"foods":[unknown]})),
            Err(RecognitionError::UnknownCatalog)
        ));
        for grams in [
            json!(-1),
            json!(0),
            json!(5001),
            json!("150 g"),
            Value::Null,
        ] {
            let mut invalid = item();
            invalid["grams"] = grams;
            assert!(parse(json!({"foods":[item(),invalid]})).is_err());
        }
        let mut invalid = item();
        invalid["catalog_id"] = Value::Null;
        assert!(parse(json!({"foods":[invalid]})).is_err());
    }

    #[test]
    fn empty_is_a_valid_no_food_answer_but_list_is_never_truncated() {
        assert!(
            parse(json!({"title":"","foods":[]}))
                .unwrap()
                .foods
                .is_empty()
        );
        assert!(matches!(
            parse(json!({"foods":vec![item();31]})),
            Err(RecognitionError::TooManyFoods)
        ));
    }

    #[test]
    fn extras_come_from_the_estimate_and_convert_sodium() {
        let mut food = item();
        food["catalog_id"] = Value::Null;
        food["per_100g"] = json!({
            "kcal": 120.0, "protein": 3.0, "carbs": 20.0, "fat": 2.0,
            "fiber": 2.5, "sugars": 4.0, "sat_fat": 0.5, "sodium_mg": 500.0
        });
        let recognition = parse(json!({"foods":[food]})).unwrap();
        let extra = recognition.foods[0].per_100g.extra.unwrap();
        assert!((extra.fiber - 2.5).abs() < 1e-9);
        assert!((extra.sodium - 0.5).abs() < 1e-9);
        assert!((extra.sat_fat - 0.5).abs() < 1e-9);
    }

    #[test]
    fn null_extras_are_unknown_and_one_known_fills_the_rest() {
        let mut food = item();
        food["catalog_id"] = Value::Null;
        food["per_100g"] = json!({
            "kcal": 120.0, "protein": 3.0, "carbs": 20.0, "fat": 2.0,
            "fiber": Value::Null, "sugars": Value::Null,
            "sat_fat": Value::Null, "sodium_mg": Value::Null
        });
        let recognition = parse(json!({"foods":[food]})).unwrap();
        assert_eq!(recognition.foods[0].per_100g.extra, None);

        let mut partial = item();
        partial["catalog_id"] = Value::Null;
        partial["per_100g"] = json!({
            "kcal": 120.0, "protein": 3.0, "carbs": 20.0, "fat": 2.0,
            "fiber": 3.0, "sugars": Value::Null,
            "sat_fat": Value::Null, "sodium_mg": Value::Null
        });
        let recognition = parse(json!({"foods":[partial]})).unwrap();
        let extra = recognition.foods[0].per_100g.extra.unwrap();
        assert!((extra.fiber - 3.0).abs() < 1e-9);
        assert_eq!(
            extra,
            ExtraNutrients {
                fiber: 3.0,
                sugars: 0.0,
                sodium: 0.0,
                sat_fat: 0.0
            }
        );
    }

    #[test]
    fn extras_past_their_container_fail_closed() {
        let mut food = item();
        food["catalog_id"] = Value::Null;
        // Sugars 50 g inside 10 g of carbs.
        food["per_100g"] = json!({
            "kcal": 120.0, "protein": 3.0, "carbs": 10.0, "fat": 2.0,
            "fiber": 1.0, "sugars": 50.0, "sat_fat": 0.5, "sodium_mg": 100.0
        });
        assert!(matches!(
            parse(json!({"foods":[food]})),
            Err(RecognitionError::Malformed)
        ));

        let mut salty = item();
        salty["catalog_id"] = Value::Null;
        // Sodium 45 g per 100 g is past pure salt.
        salty["per_100g"] = json!({
            "kcal": 120.0, "protein": 3.0, "carbs": 20.0, "fat": 2.0,
            "fiber": 1.0, "sugars": 5.0, "sat_fat": 0.5, "sodium_mg": 45000.0
        });
        assert!(matches!(
            parse(json!({"foods":[salty]})),
            Err(RecognitionError::Malformed)
        ));
    }

    #[test]
    fn catalog_foods_carry_measured_extras() {
        let recognition = parse(json!({"foods":[item()]})).unwrap();
        let extra = recognition.foods[0].per_100g.extra.unwrap();
        // White rice: 0.4 g fibre, 1 mg sodium per 100 g.
        assert!((extra.fiber - 0.4).abs() < 1e-9);
        assert!((extra.sodium - 0.001).abs() < 1e-9);
    }

    #[test]
    fn estimate_adapter_preserves_provenance_and_catalog_truth() {
        let result = MealEstimate {
            recognition: parse(json!({"title":"Rice","foods":[item()]})).unwrap(),
            model: "actual-model".into(),
            prompt_version: "fixture-v1".into(),
            diagnostics: json!({"provider":"anthropic", "usage":{"input_tokens":12,"output_tokens":5}, "finish_reason":"stop"}),
        };
        assert_eq!(result.recognition.foods[0].amount().kcal, 195.0);
        assert_eq!(result.adapter_json()["usage"]["input_tokens"], 12);
        assert_eq!(result.adapter_json()["usage"]["output_tokens"], 5);
        assert_eq!(result.adapter_json()["provider"], "anthropic");
        assert_eq!(result.adapter_json()["finish_reason"], "stop");
        assert_eq!(result.adapter_json()["model"], "actual-model");
        assert_eq!(result.adapter_json()["prompt_version"], "fixture-v1");
        assert_eq!(
            result.adapter_json()["foods"][0]["source"],
            "USDA FDC 168878"
        );
    }
}
