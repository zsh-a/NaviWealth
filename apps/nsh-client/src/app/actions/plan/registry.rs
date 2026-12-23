//! Discovery and preparation share one allowlist. Model arguments never
//! contain authority, an original snapshot, or a receipt.
use super::*;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    name: String,
    args: Value,
}

enum Input {
    Record,
    Reminder,
    Patch(&'static str),
}

struct Definition {
    name: &'static str,
    label: &'static str,
    args: Value,
    input: Input,
}

fn catalog() -> [Definition; 6] {
    [
        Definition {
            name: "record.update",
            label: "Edit record / 修改记录",
            args: json!("one propose_record_changes changes item"),
            input: Input::Record,
        },
        Definition {
            name: "settings.set",
            label: "Settings, budget, appearance, theme, health goals / 设置、月预算、外观、主题、健康目标",
            args: json!({"key":Setting::ALL.map(|key|json!({"key":key,"choices":key.choices()})),"value":"string; CNY budget, kcal calories, kg weight_goal, cm height; empty clears numeric settings"}),
            input: Input::Patch("setting"),
        },
        Definition {
            name: "reminder.change",
            label: "Set, pause, resume or remove reminder / 设置、暂停、恢复或删除提醒",
            args: json!("same as propose_reminder"),
            input: Input::Reminder,
        },
        Definition {
            name: "account.add",
            label: "Create account / 新建账户",
            args: json!({"account":"full name e.g. 资产:Bank; later items may use this exact account","purpose":AccountPurpose::ALL}),
            input: Input::Patch("create_account"),
        },
        Definition {
            name: "money.transfer",
            label: "Record a transfer / 记录转账",
            args: json!({"from":"full account","to":"full account in same currency","day":"YYYY-MM-DD","amount":"decimal string"}),
            input: Input::Patch("transfer"),
        },
        Definition {
            name: "transaction.delete",
            label: "Delete manual transaction / 删除手动交易",
            args: json!({"id":"unlinked manual transaction only; otherwise use record.delete"}),
            input: Input::Patch("delete"),
        },
    ]
}

pub(crate) fn definitions() -> impl Iterator<Item = Value> {
    catalog()
        .into_iter()
        .map(|d| json!({"name":d.name,"label":d.label,"args":d.args,"mode":"review"}))
}

pub(crate) fn actions(
    items: &[Value],
    follow_up: Vec<super::super::Shortcut>,
) -> Result<Edit, String> {
    let mut data = None;
    let mut rows = Vec::new();
    let definitions = catalog();
    for item in items {
        let Request { name, mut args } =
            serde_json::from_value(item.clone()).map_err(|_| "invalid_action")?;
        let definition = definitions
            .iter()
            .find(|d| d.name == name)
            .ok_or("unknown_action")?;
        if matches!(definition.input, Input::Reminder) {
            let (before, after) =
                reminders::prepare(&args, data.get_or_insert_with(reminders::Data::capture))?;
            let after = after.map(reminders::Reminder::snapshot);
            rows.push(Change {
                before: Snapshot::Reminder(Box::new(before.map(reminders::Reminder::snapshot))),
                patch: Patch::Reminder {
                    after: Box::new(after),
                },
            });
            continue;
        }
        if let Input::Patch(kind) = definition.input {
            if !args.is_object() || args.get("kind").is_some() {
                return Err("invalid_action".into());
            }
            args["kind"] = json!(kind);
        }
        let mut patch: Patch = serde_json::from_value(args).map_err(|_| "invalid_action")?;
        if matches!(definition.input, Input::Record) && !patch.is_record() {
            return Err("invalid_record_change".into());
        }
        if let Patch::Setting { key, value } = &mut patch {
            *value = key.canonical(value)?;
        }
        rows.push(patch.resolve()?);
    }
    prepare(rows, follow_up)
}
