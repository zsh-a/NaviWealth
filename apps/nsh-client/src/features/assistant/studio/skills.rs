//! A skill is visible, editable text plus a ceiling on this turn's tools.
//! No private prompt, executable code, scheduler or embedded credentials.
use super::*;
use crate::extension_host::RegisteredTools;
use navi_health::recognition::Lang;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub title: String,
    pub tools: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub scope: Scope,
    pub prompt: String,
}

impl Scope {
    pub fn valid(&self) -> bool {
        !self.title.trim().is_empty()
            && self.title.chars().count() <= 48
            && !self.title.chars().any(char::is_control)
            && (1..=4).contains(&self.tools.len())
            && self.tools.iter().enumerate().all(|(i, name)| {
                !self.tools[..i].contains(name)
                    && store::valid_id(name)
                    && (matches!(
                        name.as_str(),
                        "read_records"
                            | "analyze_records"
                            | "summarize_finances"
                            | "summarize_health"
                    ) || RegisteredTools::context_name(name))
            })
    }
    pub fn allows(&self, name: &str) -> bool {
        name == orchestration::NAME || self.tools.iter().any(|n| n == name)
    }
    pub fn check_available(&self, extensions: &RegisteredTools) -> Result<(), String> {
        if !self.valid() {
            return Err("invalid_skill".into());
        }
        let specs = extensions.specs();
        if self
            .tools
            .iter()
            .any(|t| RegisteredTools::context_name(t) && !specs.iter().any(|s| s.name == *t))
        {
            return Err(copy(
                "A required extension is unavailable. Check its permissions.",
                "所需扩展不可用，请检查扩展权限。",
            ));
        }
        Ok(())
    }
    pub fn summary(&self) -> String {
        self.tools
            .iter()
            .map(|name| match name.as_str() {
                "analyze_records" => copy("Reports", "对比报告"),
                "read_records" => copy("Records", "记录明细"),
                "summarize_finances" => copy("Finances", "财务汇总"),
                "summarize_health" => copy("Health", "健康汇总"),
                "read_extension_facts" => copy("Extension facts", "扩展事实"),
                _ => name.clone(),
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

impl Skill {
    pub fn valid(&self) -> bool {
        self.scope.valid()
            && !self.prompt.trim().is_empty()
            && self.prompt.chars().count() <= 1000
            && !self.prompt.chars().any(|c| c.is_control() && c != '\n')
    }
}

pub fn builtins(lang: Lang) -> [Skill; 6] {
    let copy = |en: &str, zh: &str| {
        if lang == Lang::Zh {
            zh.to_owned()
        } else {
            en.to_owned()
        }
    };
    let skill = |title: String, prompt: String, tools: &[&str]| Skill {
        scope: Scope {
            title,
            tools: tools.iter().map(|t| t.to_string()).collect(),
        },
        prompt,
    };
    let finance = "summarize_finances";
    let health = "summarize_health";
    let reports = "analyze_records";
    let records = "read_records";
    [
        skill(
            copy("Weekly review", "每周回顾"),
            copy(
                "Compare last week with the week before. Show spending, activity and intake on complete days. For linked meals, compare coverage, meal counts and average cost by currency. Suggest one thing to check next week.",
                "比较上周和再前一周的支出、完整日摄入与活动，标出记录不足的部分。按币种对比餐食关联比例、餐数和每餐费用，最后给出下周值得观察的一点。",
            ),
            &[finance, health],
        ),
        skill(
            copy("Monthly finances", "月度收支"),
            copy(
                "Review last month's income and expenses by currency. Explain the biggest category changes and refunds.",
                "按币种复盘上月收支。对比再前一个月，找出变化最大的支出类别，单列退款影响。",
            ),
            &[finance, reports],
        ),
        skill(
            copy("Spending check", "支出排查"),
            copy(
                "Compare this month's spending by merchant with the prior period. Check same-day matches, regular payments and the effect of large expenses.",
                "按商家对比本月和上期的支出，排查同日同额与周期性扣款，并说明大额消费的影响。",
            ),
            &[reports],
        ),
        skill(
            copy("Net worth changes", "净资产变化"),
            copy(
                "Explain last month's net worth change using confirmed attribution. Separate cash flows, market and FX effects. Name missing values and cost fallbacks.",
                "根据上月净资产归因，分开说明现金流、行情和汇率的影响，列明估值缺口与使用成本代替市值的部分。",
            ),
            &[finance],
        ),
        skill(
            copy("Health trends", "健康趋势"),
            copy(
                "Review recorded sleep, steps, intake and weight last month. Show coverage first. Compare intake only on complete days. Do not infer causes.",
                "回顾上月的睡眠、步数、摄入与体重。先列有效天数，摄入只比较确认记全的日期；不推断因果。",
            ),
            &[health, reports],
        ),
        skill(
            copy("Record quality", "记录完整性"),
            copy(
                "Check last week's records for possible repeats, missing days and incomplete valuations. List what to verify, without changing records.",
                "检查上周的可疑重复记录、记录空缺和估值缺口。只列待核对项，不修改数据。",
            ),
            &[finance, health, reports, records],
        ),
    ]
}

pub fn propose(id: &str, args: &Value) -> Result<Value, String> {
    let skill = Skill {
        scope: Scope {
            title: assistant_tools::string(args, "title", 48)?.into(),
            tools: serde_json::from_value(args["tools"].clone())
                .map_err(|_| "invalid_tool_arguments")?,
        },
        prompt: assistant_tools::string(args, "prompt", 1000)?.into(),
    };
    if !skill.valid() {
        return Err("invalid_tool_arguments".into());
    }
    skill
        .scope
        .check_available(&RegisteredTools::capture())
        .map_err(|_| "extension_tool_unavailable")?;
    let mut s = running(id)?;
    let exhibit = Exhibit::Skill(skill);
    if !s
        .messages
        .iter()
        .rev()
        .take_while(|m| m.role != Role::User)
        .any(|m| m.exhibit.as_deref() == Some(&exhibit))
    {
        append(&mut s, exhibit)?;
        publish(s);
    }
    Ok(json!({"status":"Preview shown. The owner must save or open the skill. Nothing has run."}))
}

pub fn save(skill: &Skill) -> Result<(), String> {
    let items = workspace().skills;
    if items.contains(skill) {
        return Ok(());
    }
    if items.len() >= 12 {
        return Err(copy(
            "Remove a saved skill first.",
            "请先移除一个已保存的技能。",
        ));
    }
    configure(|w| w.skills.push(skill.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicitly_scoped_reads_are_available() {
        for skill in [Lang::Zh, Lang::En].into_iter().flat_map(builtins) {
            assert!(skill.valid());
            assert!(skill.scope.allows("plan_work"));
            assert!(!skill.scope.allows("propose_record"));
        }
        for name in [
            "web_fetch",
            "extm_chat",
            "revise_record",
            "propose_memory",
            "ask_user",
            "memory_search",
            "propose_skill",
        ] {
            let scope = Scope {
                title: "Check".into(),
                tools: vec![name.into()],
            };
            assert!(!scope.valid(), "{name}");
        }
    }
}
