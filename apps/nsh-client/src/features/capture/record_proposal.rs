//! Structured proposals from the assistant and extensions reuse capture's domain parser and editor.
//! The persisted value is parsed again before review; only the owner can approve
//! funding accounts, and opening a proposal never saves a business record.

use crate::features::capture::{
    capture_evidence::{EvidenceSource, FieldEvidence},
    model as capture,
    model::{Draft, Record, Status, Turn},
};
use serde_json::{Value, json};

const MAX_BYTES: usize = 80_000;
#[cfg(test)]
const REVIEW_REQUEST: &str = "Review assistant-proposed records";

#[derive(Debug)]
pub struct Proposal {
    pub records: Vec<Record>,
}

fn meal_schema() -> Value {
    let nutrient = json!({"type":"number","minimum":0,"maximum":100});
    let optional = json!({"anyOf":[nutrient,{"type":"null"}]});
    let per_100g = json!({
        "type":"object","additionalProperties":false,
        "required":["kcal","protein","carbs","fat"],
        "properties":{
            "kcal":{"type":"number","minimum":0,"maximum":900},
            "protein":nutrient,"carbs":nutrient,"fat":nutrient,
            "fiber":optional,"sugars":optional,"sat_fat":optional,
            "sodium_mg":{"anyOf":[{"type":"number","minimum":0,"maximum":40000},{"type":"null"}]}
        },
        "description":"Nutrients per 100 g edible food (never whole-serving totals). protein + carbs + fat <= 105. Optional fiber/sugars must be <= carbs; sat_fat <= fat; sodium_mg is in mg (0..40000)."
    });
    let food = json!({
        "type":"object","additionalProperties":false,"required":["name","grams","per_100g"],
        "properties":{
            "name":{"type":"string","description":"Food or drink name in the user's language."},
            "grams":{"type":"number","exclusiveMinimum":0,"maximum":5000,"description":"Estimated edible weight actually consumed, in grams (> 0, <= 5000)."},
            "per_100g":per_100g,
            "catalog_id":{"anyOf":[{"type":"string"},{"type":"null"}],"description":"Omit or set null unless an exact bundled USDA catalog ID was explicitly supplied; never invent an ID."},
            "confidence":{"type":"string","enum":["high","medium","low"],"description":"Optional portion confidence: high, medium, or low."}
        }
    });
    json!({
        "type":"object","additionalProperties":false,"required":["title","foods"],
        "properties":{
            "title":{"type":"string","description":"Short everyday meal name in the user's language."},
            "foods":{"type":"array","items":food,"minItems":1,
                "maxItems":navi_health::nutrition::MAX_FOODS_PER_MEAL,"description":"Every visible edible food and drink in this meal as separate items (1 to 30)."}
        },
        "description":"One meal eaten. List every visible edible food and drink separately in foods; do not collapse multiple dishes into one item."
    })
}

pub fn schema_with_images(images: bool) -> Value {
    let nullable = json!({"type":["string","null"]});
    let currency = json!({"type":"string","enum":["CNY","HKD","USD"]});
    let money = json!({
        "type":"object","additionalProperties":false,"required":["kind","currency"],
        "properties":{
            "kind":{"type":"string","enum":["expense","income","transfer"]},
            "amount":{"type":["string","null"],"description":"Exact major-currency decimal string, at most 2 decimal places: 35 CNY is \"35.00\", never minor units \"3500\". Use null when unknown."},
            "currency":currency,"account":nullable,"other_account":nullable,"category":nullable,
            "time":nullable,"payee":{"type":"string"},"note":{"type":"string"}
        }
    });
    let unit_price = "Major-currency price per unscaled share/unit as an exact decimal string with at most 6 decimal places, e.g. \"120.123456\" USD per share. Never scaled integer units.";
    let trade_amount = json!({"type":["string","null"],"description":"Exact major-currency decimal string with at most 2 decimal places, e.g. \"12.34\" means 12.34 in the security currency. Never integer minor units. Use null when inapplicable."});
    let trade = json!({
        "type":"object","additionalProperties":false,"required":["security","currency","kind"],
        "properties":{
            "security":{"type":"string"},"currency":{"enum":["CNY","HKD","USD"],"type":"string"},
            "kind":{"enum":["opening","buy","sell","dividend"],"type":"string"},
            "quantity":{"type":["string","null"],"description":"Unscaled share or unit count as an exact decimal string with at most 6 decimal places. One share is \"1\", never the read-tool scaled value \"1000000\". Null for dividends."},
            "unit_price":{"type":["string","null"],"description":unit_price},
            "amount":trade_amount,"fee":trade_amount,"cash":nullable
        }
    });
    let mut fields = json!({
        "kind":{"type":"string","enum":["money","meal","weight","trade","balance","price","note","account","budget"]},
        "day":{"type":"string"},
        "time":{"type":["string","null"],"description":"Meal or weight only: explicit local HH:MM, otherwise null. For money use money.time."},
        "money":{"anyOf":[money,{"type":"null"}]},
        "meal":{"anyOf":[meal_schema(),{"type":"null"}]},
        "slot":{"type":["string","null"],"enum":["breakfast","lunch","dinner","snack",null]},
        "weight_kg":{"type":["number","null"]},
        "trade":{"anyOf":[trade,{"type":"null"}]},
        "balance":{"anyOf":[{"type":"object","additionalProperties":false,"required":["account","actual"],
            "properties":{"account":{"type":"string"},"actual":{"type":"string","description":"Displayed balance in major currency as an exact decimal string with at most 2 decimal places, e.g. \"123.45\", never minor units \"12345\". A positive liability balance means debt owed; a negative one means credit."}}},{"type":"null"}]},
        "price":{"anyOf":[{"type":"object","additionalProperties":false,"required":["security","currency","unit_price"],
            "properties":{"security":{"type":"string"},"currency":{"enum":["CNY","HKD","USD"],"type":"string"},
                "unit_price":{"type":"string","description":unit_price}}},{"type":"null"}]},
        "note":nullable,
        "account":{"anyOf":[{"type":"object","additionalProperties":false,"required":["name","purpose","currency","opening"],
            "properties":{"name":{"type":"string"},
                "purpose":{"enum":["cash","bank","wallet","brokerage","credit","loan"],"type":"string"},
                "currency":{"enum":["CNY","HKD","USD"],"type":"string"},"opening":nullable}},{"type":"null"}]},
        "budget":{"anyOf":[{"type":"object","additionalProperties":false,"required":["monthly"],
            "properties":{"monthly":nullable}},{"type":"null"}]}
    });
    if images {
        fields["images"] = json!({"type":"array","uniqueItems":true,"maxItems":capture::MAX_ATTACHMENTS,"items":{"type":"integer","minimum":1,"maximum":capture::MAX_ATTACHMENTS},"description":"Ordered 1-based image references for this transaction (money), meal or weight only. Use only relevant images. A shared image may appear on multiple records."});
    }
    let records = json!({
        "type":"array","minItems":1,"maxItems":capture::MAX_RECORDS,
        "items":{"type":"object","additionalProperties":false,"required":["kind","day"],
            "properties":fields,"description":"Include only the payload matching kind (for meal, also set slot); omit or set null for unrelated payload fields."},
        "description":"All records for this turn in one batch (1 to 10). Put every visible food/drink of a meal in meal.foods; put separate meals or record types as separate elements in records."
    });
    json!({"type":"object","additionalProperties":false,
    "required":["text","records"],"properties":{
        "text":{"type":"string","minLength":1,"maxLength":capture::MAX_INPUT,
            "description":"Short description of the records to review; never claim they are saved."},
        "records":records
    }})
}

/// Domain parsing checks semantic validity. This extra boundary rejects fields
/// outside the published tool schema, including fabricated approval/evidence.
fn known_fields(value: &Value, schema: &Value) -> bool {
    if value.is_null() {
        return true;
    }
    if let Some(alternatives) = schema["anyOf"].as_array() {
        return alternatives
            .iter()
            .filter(|candidate| candidate["type"] != "null")
            .any(|candidate| known_fields(value, candidate));
    }
    match value {
        Value::Object(fields) => schema["properties"].as_object().is_some_and(|properties| {
            fields.iter().all(|(key, value)| {
                properties
                    .get(key)
                    .is_some_and(|field| known_fields(value, field))
            })
        }),
        Value::Array(items) => items
            .iter()
            .all(|value| known_fields(value, &schema["items"])),
        _ => true,
    }
}

/// Fill omitted optional tool fields with their canonical defaults before
/// delegating to `capture::parse_records`, without altering any supplied value.
fn normalize_records(records: &Value) -> Value {
    let Some(items) = records.as_array() else {
        return records.clone();
    };
    let normalized = items
        .iter()
        .map(|item| {
            let mut item = item.clone();
            if item["kind"] == "money"
                && let Some(money) = item.get_mut("money").and_then(Value::as_object_mut)
            {
                for key in ["amount", "account", "other_account", "category", "time"] {
                    money.entry(key).or_insert(Value::Null);
                }
                for key in ["payee", "note"] {
                    money.entry(key).or_insert_with(|| json!(""));
                }
            }
            item
        })
        .collect();
    Value::Array(normalized)
}

pub fn parse(value: &Value) -> Result<Proposal, String> {
    parse_with_images(value, 0)
}

pub fn parse_with_images(value: &Value, image_count: usize) -> Result<Proposal, String> {
    parse_normalized(value, image_count).map(|(proposal, _)| proposal)
}

fn parse_normalized(value: &Value, image_count: usize) -> Result<(Proposal, Value), String> {
    if image_count > capture::MAX_ATTACHMENTS {
        return Err("capture_invalid_image".into());
    }
    if value.to_string().len() > MAX_BYTES {
        return Err("capture_invalid_records".into());
    }
    if !known_fields(value, &schema_with_images(image_count > 0)) {
        return Err("capture_invalid_fields".into());
    }
    value["text"]
        .as_str()
        .map(str::trim)
        .filter(|text| {
            !text.is_empty()
                && text.chars().count() <= capture::MAX_INPUT
                && !text
                    .chars()
                    .any(|c| c.is_control() && c != '\n' && c != '\t')
        })
        .ok_or("capture_invalid_text")?;
    let normalized = normalize_records(&value["records"]);
    let records = capture::parse_records(&normalized).map_err(str::to_owned)?;
    if !capture::valid_image_numbers(&records, image_count) {
        return Err("capture_invalid_image".into());
    }
    Ok((Proposal { records }, normalized))
}

pub(crate) fn account_evidence(record: &Record) -> Vec<FieldEvidence> {
    let fields = match record {
        Record::Money { draft, .. } => vec![
            ("account", draft.account.is_some()),
            ("other_account", draft.other_account.is_some()),
        ],
        Record::Trade { cash, .. } => vec![("cash", cash.is_some())],
        Record::Balance { .. } => vec![("account", true)],
        _ => Vec::new(),
    };
    fields
        .into_iter()
        .filter(|(_, present)| *present)
        .map(|(field, _)| FieldEvidence {
            field: field.into(),
            source: EvidenceSource::Inferred,
            reason: String::new(),
        })
        .collect()
}

/// Populate a fresh draft only after the owner opens the proposed records.
/// No network or storage is used here. Capture's normal editable review and
/// atomic confirmation remain responsible for the final write and Undo.
#[cfg(test)]
pub fn apply(value: &Value, draft: &mut Draft) -> Result<(), String> {
    apply_with_images(value, draft, &[], REVIEW_REQUEST)
}

pub fn apply_with_images(
    value: &Value,
    draft: &mut Draft,
    images: &[String],
    owner_text: &str,
) -> Result<(), String> {
    let (proposal, normalized) = parse_normalized(value, images.len())?;
    let evidence: Vec<_> = proposal.records.iter().map(account_evidence).collect();
    let mut reply = json!({"records":normalized});
    for (record, evidence) in reply["records"]
        .as_array_mut()
        .expect("parsed records")
        .iter_mut()
        .zip(&evidence)
    {
        record["evidence"] = json!(evidence);
    }
    // The tool description is model-authored. Never replay it as owner text:
    // a later capture correction verifies selected accounts against owner text.
    draft.input = owner_text.into();
    draft.correction.clear();
    draft.attachments.clear();
    draft.answers.clear();
    draft.transcript = vec![
        Turn::Owner {
            text: owner_text.into(),
            images: images.to_vec(),
        },
        Turn::Assistant {
            reply: reply.to_string(),
            records: proposal.records.len(),
            questions: Vec::new(),
            provider_output: None,
        },
    ];
    draft.records = proposal.records;
    draft.evidence = evidence;
    draft.status = Status::Ready;
    draft.model = "Assistant".into();
    draft.extension_origin = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::capture::capture_evidence;

    fn money() -> Value {
        json!({"kind":"money","day":"2026-11-27","money":{
            "kind":"expense","amount":"35.00","currency":"CNY",
            "account":null,"other_account":null,"category":"支出:餐饮",
            "time":null,"payee":"Lunch","note":""}})
    }

    fn proposal(record: Value) -> Value {
        json!({"text":"午餐35元","records":[record]})
    }

    #[test]
    fn proposals_reject_questions_and_navigation() {
        for field in ["question", "questions", "destination"] {
            let mut value = proposal(money());
            value[field] = json!("unexpected");
            assert_eq!(parse(&value).unwrap_err(), "capture_invalid_fields");
        }
    }

    fn draft() -> Draft {
        serde_json::from_value(json!({"id":"capture:proposal","created_at_ms":123,
            "input":"","correction":"","photo":null,"records":[],
            "status":"Editing","model":""}))
        .unwrap()
    }

    #[test]
    fn missing_money_fields_stay_editable_and_exact() {
        let mut value = money();
        for field in ["amount", "account", "category"] {
            value["money"][field] = Value::Null;
        }
        let result = parse(&proposal(value)).unwrap();
        let Record::Money { draft, .. } = &result.records[0] else {
            panic!("money record");
        };
        assert!(draft.valid());
        assert!(draft.amount.is_none());
        assert!(draft.account.is_none());
        assert!(draft.category.is_none());
        assert!(
            account_evidence(&result.records[0]).is_empty(),
            "missing accounts are not inferred values"
        );

        let result = parse(&proposal(money())).unwrap();
        let Record::Money { draft, .. } = &result.records[0] else {
            panic!("money record");
        };
        assert_eq!(draft.amount.as_deref(), Some("35.00"));
        for amount in [json!(35.0), json!("35.005"), json!("-35"), json!("0")] {
            let mut invalid = money();
            invalid["money"]["amount"] = amount;
            assert!(parse(&proposal(invalid)).is_err());
        }
    }

    #[test]
    fn model_text_never_approves_accounts_and_restart_preserves_review() {
        let mut value = proposal(money());
        value["text"] = json!("从资产:现金支付午餐35元");
        value["records"][0]["money"]["account"] = json!("资产:现金");
        let mut draft = draft();
        apply(&value, &mut draft).unwrap();
        assert_eq!(draft.id, "capture:proposal");
        assert_eq!(draft.created_at_ms, 123);
        assert_eq!(draft.status, Status::Ready);
        assert_eq!(draft.transcript.len(), 2);
        assert_eq!(draft.input, REVIEW_REQUEST);
        assert!(draft.account_needs_approval(0, "account", &[]));
        assert!(!capture_evidence::accounts_approved(&draft, &[]));
        let Turn::Assistant { reply, .. } = &draft.transcript[1] else {
            panic!("review reply");
        };
        assert_eq!(
            capture::parse_records(&serde_json::from_str::<Value>(reply).unwrap()["records"])
                .unwrap(),
            draft.records
        );
        let restored: Draft = serde_json::from_value(json!(draft)).unwrap();
        assert_eq!(draft, restored);
        // A later recognition reply cannot turn the model-authored account
        // mention in the proposal description into evidence from the owner.
        let mut correction = value.clone();
        correction["records"][0]["evidence"] =
            json!([{"field":"account","source":"text","reason":"named"}]);
        assert!(apply(&correction, &mut draft).is_err());
        assert_eq!(draft, restored, "forged evidence cannot alter the review");
        assert!(draft.account_needs_approval(0, "account", &[]));
        draft.mark_owner_field(0, "account");
        assert!(capture_evidence::accounts_approved(&draft, &[]));
    }

    #[test]
    fn rejects_unknown_approvals_photos_duplicates_and_partial_batches() {
        let mut unknown = proposal(money());
        unknown["approved"] = json!(true);
        assert!(parse(&unknown).is_err());
        let mut evidence = proposal(money());
        evidence["records"][0]["evidence"] =
            json!([{"field":"account","source":"owner","reason":"approved"}]);
        assert!(parse(&evidence).is_err());
        let mut nested = proposal(money());
        nested["records"][0]["money"]["approved"] = json!(true);
        assert!(parse(&nested).is_err());
        let meal = json!({"kind":"meal","day":"2026-11-27","slot":"lunch","images":[1],"meal":{"title":"rice","foods":[{"name":"rice","grams":100,
                "catalog_id":null,"confidence":"high",
                "per_100g":{"kcal":100,"protein":2,"carbs":22,"fat":0}}]}});
        assert!(parse(&proposal(meal.clone())).is_err());
        let mut text_meal = meal;
        text_meal.as_object_mut().unwrap().remove("images");
        assert!(parse(&proposal(text_meal)).is_ok());
        assert!(parse(&json!({"text":"repeat","records":[money(),money()]})).is_err());
        let bad = json!({"text":"partial","records":[money(),{
            "kind":"weight","day":"2026-11-27","weight_kg":-1} ]});
        let mut untouched = draft();
        let before = untouched.clone();
        assert!(apply(&bad, &mut untouched).is_err());
        assert_eq!(untouched, before);
    }

    #[test]
    fn photo_proposals_bind_only_current_images_and_keep_owner_input() {
        let record = json!({"kind":"meal","day":"2026-11-27","slot":"lunch","images":[2,1],"meal":{"title":"rice","foods":[{"name":"rice","grams":100,
                "catalog_id":null,"confidence":"high",
                "per_100g":{"kcal":100,"protein":2,"carbs":22,"fat":0}}]}});
        let value = proposal(record);
        assert!(parse_with_images(&value, 1).is_err());
        assert!(parse_with_images(&value, 5).is_err());
        let mut result = draft();
        apply_with_images(
            &value,
            &mut result,
            &["first.jpg".into(), "second.jpg".into()],
            "I ate this",
        )
        .unwrap();
        assert_eq!(result.input, "I ate this");
        assert_eq!(result.sent_images(), ["first.jpg", "second.jpg"]);
        assert_eq!(result.records[0].image_numbers(), &[2, 1]);
        assert_eq!(
            result.photos_for(&result.records[0]).unwrap(),
            ["second.jpg", "first.jpg"]
        );
        let mut invalid = value;
        invalid["records"][0]["images"] = json!([1, 3]);
        let before = result.clone();
        assert!(
            apply_with_images(
                &invalid,
                &mut result,
                &["first.jpg".into(), "second.jpg".into()],
                "new input"
            )
            .is_err()
        );
        assert_eq!(result, before);
    }

    #[test]
    fn rejects_empty_oversized_and_contradictory_proposals() {
        for value in [
            json!({"text":"empty","records":[]}),
            json!({"text":" ","records":[money()]}),
            json!({"text":"x".repeat(capture::MAX_INPUT+1),"records":[money()]}),
            json!({"text":"many","records":vec![money();11]}),
            json!({"text":"control\u{0}","records":[money()]}),
        ] {
            assert!(parse(&value).is_err());
        }
        let mut both = proposal(money());
        both["records"][0]["weight_kg"] = json!(75);
        assert!(parse(&both).is_err());
    }

    #[test]
    fn other_capture_records_keep_exact_values_and_account_review() {
        let value = json!({"text":"Review these records","records":[
            {"kind":"weight","day":"2026-11-27","weight_kg":72.5},
            {"kind":"trade","day":"2026-11-27","trade":{
                "security":"AAPL","currency":"USD","kind":"buy",
                "quantity":"1.000001","unit_price":"120.123456","amount":null,
                "fee":"0.01","cash":"资产/USD:Broker"}},
            {"kind":"balance","day":"2026-11-27","balance":{
                "account":"资产:现金","actual":"123.45"}},
            {"kind":"price","day":"2026-11-27","price":{
                "security":"AAPL","currency":"USD","unit_price":"121.234567"}},
            {"kind":"note","day":"2026-11-27","note":"Walked after lunch"}
        ]});
        let mut draft = draft();
        apply(&value, &mut draft).unwrap();
        assert_eq!(draft.records.len(), 5);
        assert!(matches!(
            draft.records[1],
            Record::Trade {
                quantity: 1_000_001,
                price: 120_123_456,
                fee: 1,
                ..
            }
        ));
        assert!(matches!(
            draft.records[2],
            Record::Balance { actual: 12_345, .. }
        ));
        assert!(matches!(
            draft.records[3],
            Record::Price {
                price: 121_234_567,
                ..
            }
        ));
        assert!(draft.account_needs_approval(1, "cash", &[]));
        assert!(draft.account_needs_approval(2, "account", &[]));
        draft.mark_owner_field(1, "cash");
        draft.mark_owner_field(2, "account");
        assert!(capture_evidence::accounts_approved(&draft, &[]));
    }

    #[test]
    fn tool_schema_distinguishes_proposal_decimals_from_read_tool_units() {
        let schema = schema_with_images(false);
        let fields = &schema["properties"]["records"]["items"]["properties"];
        for (kind, field) in [
            ("money", "amount"),
            ("trade", "amount"),
            ("trade", "fee"),
            ("balance", "actual"),
        ] {
            let description = fields[kind]["anyOf"][0]["properties"][field]["description"]
                .as_str()
                .unwrap();
            assert!(description.contains("major"));
            assert!(description.contains("2 decimal places"));
        }
        for kind in ["trade", "price"] {
            let description = fields[kind]["anyOf"][0]["properties"]["unit_price"]["description"]
                .as_str()
                .unwrap();
            assert!(description.contains("Major-currency"));
            assert!(description.contains("6 decimal places"));
        }
        assert!(
            fields["trade"]["anyOf"][0]["properties"]["quantity"]["description"]
                .as_str()
                .unwrap()
                .contains("Unscaled")
        );
        let meal = &fields["meal"]["anyOf"][0];
        assert_eq!(
            schema["properties"]["records"]["items"]["required"],
            json!(["kind", "day"])
        );
        assert_eq!(meal["required"], json!(["title", "foods"]));
        assert_eq!(
            meal["properties"]["foods"]["items"]["required"],
            json!(["name", "grams", "per_100g"])
        );
        assert_eq!(
            meal["properties"]["foods"]["items"]["properties"]["per_100g"]["required"],
            json!(["kcal", "protein", "carbs", "fat"])
        );
    }

    #[test]
    fn minimal_multi_food_meal_omitting_optional_fields_parses_and_round_trips() {
        let value = json!({
            "text": "午餐：牛肉面、清炒青菜和豆浆",
            "records": [{
                "kind": "meal",
                "day": "2026-11-30",
                "slot": "lunch",
                "images": [1],
                "meal": {
                    "title": "牛肉面套餐",
                    "foods": [
                        {"name": "牛肉面", "grams": 380, "per_100g": {"kcal": 125, "protein": 7.5, "carbs": 16, "fat": 3.2}},
                        {"name": "清炒青菜", "grams": 120, "per_100g": {"kcal": 55, "protein": 2.1, "carbs": 4.2, "fat": 3.1}},
                        {"name": "无糖豆浆", "grams": 250, "per_100g": {"kcal": 33, "protein": 3.0, "carbs": 1.8, "fat": 1.6}}
                    ]
                }
            }]
        });
        let mut target = draft();
        apply_with_images(&value, &mut target, &["lunch.jpg".into()], "").unwrap();
        let [
            Record::Meal {
                estimate, images, ..
            },
        ] = target.records.as_slice()
        else {
            panic!("expected meal record")
        };
        assert_eq!(estimate.foods.len(), 3);
        assert_eq!(images, &[1]);
        let Turn::Assistant { reply, .. } = &target.transcript[1] else {
            panic!("expected assistant turn")
        };
        assert_eq!(
            capture::parse_records(&serde_json::from_str::<Value>(reply).unwrap()["records"])
                .unwrap(),
            target.records
        );

        let mut text_only = value;
        text_only["records"][0]
            .as_object_mut()
            .unwrap()
            .remove("images");
        let mut text_draft = draft();
        apply(&text_only, &mut text_draft).unwrap();
        assert!(text_draft.records[0].image_numbers().is_empty());
    }

    #[test]
    fn meal_validation_returns_specific_safe_error_codes() {
        let base_meal = |meal: Value| {
            json!({
                "text": "Lunch",
                "records": [{
                    "kind": "meal",
                    "day": "2026-11-30",
                    "slot": "lunch",
                    "meal": meal
                }]
            })
        };
        let bad_catalog = base_meal(json!({
            "title": "Rice",
            "foods": [{"name": "Rice", "grams": 150, "catalog_id": "invented-id",
                "per_100g": {"kcal": 130, "protein": 2.7, "carbs": 28, "fat": 0.3}}]
        }));
        assert_eq!(
            parse(&bad_catalog).unwrap_err(),
            "capture_invalid_meal_catalog"
        );

        let bad_nutrients = base_meal(json!({
            "title": "Greens",
            "foods": [{"name": "Broccoli", "grams": 150,
                "per_100g": {"kcal": 35, "protein": 2.8, "carbs": 1.0, "fat": 0.4, "fiber": 5.0}}]
        }));
        assert_eq!(
            parse(&bad_nutrients).unwrap_err(),
            "capture_invalid_meal_nutrients"
        );

        let empty_foods = base_meal(json!({"title": "Empty", "foods": []}));
        assert_eq!(
            parse(&empty_foods).unwrap_err(),
            "capture_invalid_meal_empty"
        );

        let mut bad_image = base_meal(json!({
            "title": "Rice",

            "foods": [{"name": "Rice", "grams": 150,
                "per_100g": {"kcal": 130, "protein": 2.7, "carbs": 28, "fat": 0.3}}]
        }));
        bad_image["records"][0]["images"] = json!([2]);
        assert_eq!(
            parse_with_images(&bad_image, 1).unwrap_err(),
            "capture_invalid_image"
        );
    }
}
