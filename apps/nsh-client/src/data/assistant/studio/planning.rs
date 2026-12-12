//! Owner-driven execution. Only a committed report advances the cursor.
use super::*;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub title: String,
    pub steps: Vec<Dimension>,
    pub done: usize,
    pub period: String,
    pub currency: Currency,
    #[serde(flatten)]
    pub spending: Spending,
    pub anchor: Option<Day>,
    #[serde(default)]
    pub drill_down: bool,
    #[serde(default)]
    pub basis: Option<Basis>,
}
impl Plan {
    pub fn depends_on_category(&self, index: usize) -> bool {
        self.drill_down
            && index > 0
            && self.steps.get(index) == Some(&Dimension::Merchant)
            && self.steps[index - 1] == Dimension::Category
    }

    pub fn adjusted(mut self, old: Option<&Plan>) -> Self {
        if let Some(old) = old
            && self.period == old.period
            && self.currency == old.currency
            && self.spending == old.spending
            && self.drill_down == old.drill_down
            && self.steps.starts_with(&old.steps[..old.done])
            && self.depends_on_category(old.done) == old.depends_on_category(old.done)
        {
            self.done = old.done;
            self.anchor = old.anchor;
            self.basis = old.basis.clone();
        }
        self
    }
    pub fn rewind(&mut self) {
        if self.done > 0 {
            self.done -= 1;
            if self.steps[self.done] == Dimension::Category {
                self.basis = None;
            }
            if self.done == 0 {
                self.anchor = None;
            }
        }
    }

    pub fn standard() -> Self {
        Self {
            title: copy("Weekly review", "每周复盘"),
            steps: vec![
                Dimension::Category,
                Dimension::Merchant,
                Dimension::Repeat,
                Dimension::Nutrition,
                Dimension::Sleep,
            ],
            done: 0,
            period: "week".into(),
            currency: Currency::CNY,
            spending: Spending::default(),
            anchor: None,
            drill_down: false,
            basis: None,
        }
    }
    pub(super) fn valid(&self) -> bool {
        !self.title.trim().is_empty()
            && self.title.len() <= 240
            && (1..=9).contains(&self.steps.len())
            && self.done <= self.steps.len()
            && matches!(self.period.as_str(), "week" | "month" | "quarter")
            && self.spending.valid(self.currency)
            && self
                .steps
                .iter()
                .enumerate()
                .all(|(i, s)| !self.steps[..i].contains(s))
            && (!self.drill_down
                || self
                    .steps
                    .windows(2)
                    .any(|w| w == [Dimension::Category, Dimension::Merchant]))
            && (self.done == 0) == self.anchor.is_none()
            && (self.drill_down && self.steps[..self.done].contains(&Dimension::Category))
                == self.basis.is_some()
            && self.basis.as_ref().is_none_or(|b| {
                self.drill_down
                    && self.done > 0
                    && (b.category.is_some() || self.depends_on_category(self.done))
                    && b.category.as_ref().is_none_or(|a| {
                        a.currency() == self.currency && a.kind() == AccountKind::Expenses
                    })
            })
    }
    pub fn restart(&self) -> Self {
        Self {
            done: 0,
            anchor: None,
            basis: None,
            ..self.clone()
        }
    }
    fn next(&self) -> Result<Request, String> {
        let day = self.anchor.unwrap_or_else(clock::today);
        let args = if self.period == "quarter" {
            json!({"from":day.plus_days(-89),"to":day})
        } else {
            json!({"period":self.period})
        };
        let dates = Spans::parse(&args, day, crate::i18n::s().week_start())?;
        Ok(Request {
            current: dates.current,
            previous: dates.previous,
            currency: self.currency,
            group: *self.steps.get(self.done).ok_or("plan_complete")?,
            spending: if self.steps[self.done].health() {
                Spending::default()
            } else {
                self.spending.clone()
            },
        })
    }
}

pub fn propose_plan(session: &str, args: &Value) -> Result<Value, String> {
    let mut s = running(session)?;
    if s.workspace.plan.is_some() {
        return Err("plan_already_exists".into());
    }
    let currency =
        serde_json::from_value(args["currency"].clone()).map_err(|_| "invalid_currency")?;
    let plan = Plan {
        title: assistant_tools::string(args, "title", 60)?.into(),
        steps: serde_json::from_value(args["steps"].clone()).map_err(|_| "invalid_steps")?,
        period: assistant_tools::string(args, "period", 12)?.into(),
        currency,
        spending: {
            let mut fields = args.clone();
            let prior = s
                .workspace
                .lens
                .as_ref()
                .filter(|l| l.source == "report" && args["reset"] != true);
            let original = prior.map(Lens::spending).unwrap_or_default();
            let defaults = json!(original);
            for key in ["filter", "exclude", "omit_largest"] {
                if fields.get(key).is_none() {
                    fields[key] = defaults[key].clone();
                }
            }
            Spending {
                category: original.category.filter(|a| a.currency() == currency),
                ..Spending::from_args(&fields)?
            }
        },
        drill_down: args["drill_down"].as_bool().unwrap_or_default(),
        basis: None,
        done: 0,
        anchor: None,
    };
    if !plan.valid() {
        return Err("invalid_plan".into());
    }
    s.workspace.plan = Some(plan);
    local(|c| store::save_session(c, &s))?;
    publish(s);
    Ok(
        json!({"status":"Plan ready in the local analysis menu. Owner controls each step; nothing has run."}),
    )
}
pub fn advance() -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the current task", "请等待任务结束"));
    }
    let mut s = current().ok_or("session_missing")?;
    if is_archived_segment() {
        return Err(copy("Return to latest messages", "请先返回最新消息"));
    }
    let p = s.workspace.plan.as_mut().ok_or("plan_missing")?;
    p.anchor.get_or_insert_with(clock::today);
    let mut request = p.next()?;
    if p.depends_on_category(p.done) {
        let basis = p.basis.as_ref().ok_or("invalid_plan")?;
        let parent = Request {
            group: Dimension::Category,
            ..request.clone()
        }
        .calculate()?;
        if parent.revision != Some(basis.revision) || parent.leading_category != basis.category {
            return Err(copy(
                "Records changed. Revisit the category step first.",
                "记录已变更，请返回上一步重新分析分类。",
            ));
        }
        let Some(category) = basis.category.clone() else {
            return Err(copy(
                "No positive spending. Adjust the scope or turn off category focus.",
                "没有正支出，请调整范围或关闭分类聚焦。",
            ));
        };
        request.spending.category = Some(category);
    }
    let report = request.calculate()?;
    p.done += 1;
    if p.depends_on_category(p.done) {
        p.basis = Some(Basis {
            category: report.leading_category.clone(),
            revision: report.revision.ok_or("analysis_source")?,
        });
    }
    append(&mut s, Exhibit::Report(report))?;
    publish(s);
    Ok(())
}
