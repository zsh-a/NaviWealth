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

fn catalog() -> [Definition; 16] {
    [
        Definition {
            name: "tracker.log",
            label: "Log a daily tracker / 记录日常追踪、打卡",
            args: json!({"extension":"from find_actions scope trackers","tracker":"exact tracker id","amount":"integer string in declared units, duration minutes or scale 1–5; omit for occurrence","day":"YYYY-MM-DD, omit both day and time for now","time":"HH:MM local"}),
            input: Input::Patch("log_tracker"),
        },
        Definition {
            name: "mapping.set",
            label: "Map payment method or merchant category / 支付方式映射和商家分类规则",
            args: json!({"scope":"exact read_import scope","name":"exact method or payee","provider":"provider key for method only; omit for merchant","account":"full account or category; omit with remove:true to forget"}),
            input: Input::Patch("mapping"),
        },
        Definition {
            name: "import.row",
            label: "Edit statement draft row / 修改账单行分类或勾选",
            args: json!({"scope":"exact read_import scope","row":"one-based integer","category":"optional full category","selected":"optional boolean; only new rows can be included"}),
            input: Input::Patch("import_row"),
        },
        Definition {
            name: "record.remove",
            label: "Delete meal, manual weight or note / 删除饮食、手动体重或复盘笔记",
            args: json!({"target":"{record:meal,id} or {record:weight|note,day}; for photos, scale or linked records use record.delete"}),
            input: Input::Patch("remove_record"),
        },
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
            name: "account.archive",
            label: "Archive or restore account / 归档或恢复账户",
            args: json!({"account":"full existing account","archived":"boolean; false restores. Archiving clears related payment mappings and pending import choices."}),
            input: Input::Patch("archive"),
        },
        Definition {
            name: "account.purpose",
            label: "Change account purpose / 修改账户用途",
            args: json!({"account":"full existing account","purpose":AccountPurpose::ALL}),
            input: Input::Patch("purpose"),
        },
        Definition {
            name: "favorite.save",
            label: "Save meal as favorite / 收藏常用餐",
            args: json!({"meal_id":"saved meal id","title":"optional name"}),
            input: Input::Patch("save_favorite"),
        },
        Definition {
            name: "favorite.log",
            label: "Log a meal from favorites / 记录常用餐",
            args: json!({"id":"favorite id","day":"YYYY-MM-DD","slot":navi_health::meal::MealSlot::ALL}),
            input: Input::Patch("log_favorite"),
        },
        Definition {
            name: "favorite.rename",
            label: "Rename favorite meal / 常用餐改名",
            args: json!({"id":"favorite id","title":"new name"}),
            input: Input::Patch("rename_favorite"),
        },
        Definition {
            name: "favorite.remove",
            label: "Remove favorite meal / 取消收藏常用餐",
            args: json!({"id":"favorite id; for photos use health.favorites"}),
            input: Input::Patch("remove_favorite"),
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
        .chain(assets::definitions())
}

pub(crate) fn actions(
    items: &[Value],
    follow_up: Vec<super::super::Shortcut>,
) -> Result<Edit, String> {
    let mut context = assets::Context::default();
    let mut data = None;
    let mut rows = Vec::new();
    let definitions = catalog();
    for item in items {
        let Request { name, mut args } =
            serde_json::from_value(item.clone()).map_err(|_| "invalid_action")?;
        let Some(definition) = definitions.iter().find(|d| d.name == name) else {
            rows.push(context.resolve(item)?);
            continue;
        };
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
