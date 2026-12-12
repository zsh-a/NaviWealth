//! Owner-driven execution. Only a committed report advances the cursor.
use super::*;

/// Each child reads one earlier result. Step names are unique, so a link
/// remains unambiguous when independent steps move around it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub step: Dimension,
    pub from: Dimension,
}

impl Link {
    pub fn valid(&self, steps: &[Dimension]) -> bool {
        !self.step.health()
            && matches!(self.from, Dimension::Category | Dimension::Merchant)
            && steps
                .iter()
                .position(|d| *d == self.step)
                .is_some_and(|n| steps[..n].contains(&self.from))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub source: Dimension,
    pub leader: Option<Focus>,
    revision: [u8; 32],
}

impl Checkpoint {
    fn from_report(report: &Report) -> Result<Self, String> {
        Ok(Self {
            source: report.request.group,
            leader: report.leader.clone(),
            revision: report.revision.ok_or("analysis_source")?,
        })
    }

    fn valid(&self, currency: Currency) -> bool {
        match (&self.leader, self.source) {
            (None, _) => true,
            (Some(Focus::Category(a)), Dimension::Category) => {
                a.kind() == AccountKind::Expenses && a.currency() == currency
            }
            (Some(Focus::Merchant(name)), Dimension::Merchant) => {
                !name.is_empty() && name.trim() == name && name.len() <= 1024
            }
            _ => false,
        }
    }
}

// Convert existing local plan data on read. The tool protocol and all
// subsequent writes use only the ordered links and checkpoints.
fn read_links<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Link>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Links(Vec<Link>),
        CategoryToMerchant(bool),
    }
    Ok(match Stored::deserialize(d)? {
        Stored::Links(links) => links,
        Stored::CategoryToMerchant(false) => vec![],
        Stored::CategoryToMerchant(true) => vec![Link {
            step: Dimension::Merchant,
            from: Dimension::Category,
        }],
    })
}
fn read_checkpoints<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Checkpoint>, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct CategoryResult {
        category: Option<Account>,
        revision: [u8; 32],
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Results(Vec<Checkpoint>),
        Category(Option<CategoryResult>),
    }
    Ok(match Stored::deserialize(d)? {
        Stored::Results(results) => results,
        Stored::Category(None) => vec![],
        Stored::Category(Some(result)) => vec![Checkpoint {
            source: Dimension::Category,
            leader: result.category.map(Focus::Category),
            revision: result.revision,
        }],
    })
}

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
    #[serde(default, alias = "drill_down", deserialize_with = "read_links")]
    pub links: Vec<Link>,
    #[serde(default, alias = "basis", deserialize_with = "read_checkpoints")]
    pub checkpoints: Vec<Checkpoint>,
}
impl Plan {
    pub fn parent(&self, step: Dimension) -> Option<Dimension> {
        self.links.iter().find(|l| l.step == step).map(|l| l.from)
    }

    fn checkpoint(&self, source: Dimension) -> Option<&Checkpoint> {
        self.checkpoints.iter().find(|p| p.source == source)
    }

    pub fn prerequisite(&self) -> Option<&Checkpoint> {
        self.checkpoint(self.parent(*self.steps.get(self.done)?)?)
    }

    pub fn detach_next(&mut self) {
        if let Some(step) = self.steps.get(self.done) {
            self.links.retain(|link| link.step != *step);
        }
    }

    pub fn adjusted(mut self, old: Option<&Plan>) -> Self {
        if let Some(old) = old
            && self.period == old.period
            && self.currency == old.currency
            && self.spending == old.spending
            && self.steps.starts_with(&old.steps[..old.done])
            && self.links.iter().all(|l| {
                !old.steps[..old.done].contains(&l.from) || old.checkpoint(l.from).is_some()
            })
            && old.steps[..old.done]
                .iter()
                .all(|&step| self.parent(step) == old.parent(step))
        {
            self.done = old.done;
            self.anchor = old.anchor;
            self.checkpoints = old.checkpoints.clone();
        }
        self
    }
    pub fn rewind(&mut self) {
        self.rewind_to(self.done.saturating_sub(1));
    }
    pub fn rewind_to(&mut self, index: usize) {
        self.done = self.done.min(index);
        self.checkpoints
            .retain(|p| self.steps[..self.done].contains(&p.source));
        if self.done == 0 {
            self.anchor = None;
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
            links: vec![],
            checkpoints: vec![],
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
            && self.links.len() < self.steps.len()
            && self.links.iter().enumerate().all(|(i, l)| {
                l.valid(&self.steps) && !self.links[..i].iter().any(|prev| prev.step == l.step)
            })
            && (self.done == 0) == self.anchor.is_none()
            && self.checkpoints.len() <= 2
            && self.checkpoints.iter().enumerate().all(|(i, p)| {
                matches!(p.source, Dimension::Category | Dimension::Merchant)
                    && self.steps[..self.done].contains(&p.source)
                    && !self.checkpoints[..i]
                        .iter()
                        .any(|other| other.source == p.source)
                    && p.valid(self.currency)
            })
            && self.links.iter().all(|l| {
                !self.steps[..self.done].contains(&l.from) || self.checkpoint(l.from).is_some()
            })
            && self.steps[..self.done].iter().all(|step| {
                self.parent(*step).is_none_or(|parent| {
                    self.checkpoint(parent)
                        .is_some_and(|cp| cp.leader.is_some())
                })
            })
    }
    pub fn restart(&self) -> Self {
        Self {
            done: 0,
            anchor: None,
            checkpoints: vec![],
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
        let group = *self.steps.get(self.done).ok_or("plan_complete")?;
        let mut request = Request {
            current: dates.current,
            previous: dates.previous,
            currency: self.currency,
            group,
            spending: if group.health() {
                Spending::default()
            } else {
                self.spending.clone()
            },
        };
        // All links point backwards. Verify from root to leaf so each result
        // uses exactly the same narrowed population as its original step.
        let mut ancestors = Vec::new();
        let mut node = group;
        while let Some(source) = self.parent(node) {
            ancestors.push(self.checkpoint(source).ok_or("invalid_plan")?);
            node = source;
        }
        for saved in ancestors.into_iter().rev() {
            let actual = Request {
                group: saved.source,
                ..request.clone()
            }
            .calculate()?;
            if Checkpoint::from_report(&actual)? != *saved {
                return Err(format!(
                    "{} · {}",
                    copy("Records changed. Revisit", "记录已变化，请重算"),
                    saved.source.title()
                ));
            }
            saved
                .leader
                .as_ref()
                .ok_or_else(|| {
                    copy(
                        "No positive spending. Adjust the scope.",
                        "没有正支出，请调整范围。",
                    )
                })?
                .apply(&mut request.spending);
        }
        Ok(request)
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
                merchant: original.merchant,
                ..Spending::from_args(&fields)?
            }
        },
        links: args
            .get("links")
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()
            .map_err(|_| "invalid_links")?
            .unwrap_or_default(),
        checkpoints: vec![],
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
    let report = p.next()?.calculate()?;
    if matches!(
        report.request.group,
        Dimension::Category | Dimension::Merchant
    ) {
        p.checkpoints.push(Checkpoint::from_report(&report)?);
    }
    p.done += 1;
    append(&mut s, Exhibit::Report(report))?;
    publish(s);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_review_keeps_its_cursor_and_source_without_replaying() {
        let plan: Plan = serde_json::from_value(json!({
            "title":"Weekly review","steps":["category","merchant"],"period":"week",
            "currency":"CNY","anchor":"2026-12-12","done":1,
            "drill_down":true,"basis":{"category":"支出:餐饮","revision":vec![7;32]}
        }))
        .unwrap();
        assert!(plan.valid());
        assert_eq!(plan.prerequisite().unwrap().revision, [7; 32]);
        let saved = json!(plan);
        assert_eq!(saved["done"], 1);
        assert_eq!(saved["links"][0]["step"], "merchant");
        assert!(saved.get("drill_down").is_none());
    }

    #[test]
    fn dependencies_are_ordered_unique_and_money_only() {
        use Dimension::*;
        let mut plan = Plan {
            title: "Spending".into(),
            steps: vec![Category, Sleep, Merchant, Day],
            done: 0,
            period: "week".into(),
            currency: Currency::CNY,
            spending: Spending::default(),
            anchor: None,
            links: vec![],
            checkpoints: vec![],
        };
        for (step, from) in [
            (Merchant, Merchant),
            (Category, Merchant),
            (Sleep, Category),
            (Day, Sleep),
            (Account, Category),
        ] {
            plan.links = vec![Link { step, from }];
            assert!(!plan.valid(), "{step:?} from {from:?}");
        }
        plan.links = vec![
            Link {
                step: Merchant,
                from: Category,
            },
            Link {
                step: Day,
                from: Merchant,
            },
        ];
        assert!(plan.valid());
        plan.links.push(Link {
            step: Day,
            from: Category,
        });
        assert!(!plan.valid());
        plan.links.pop();
        plan.anchor = Some("2026-12-12".parse().unwrap());
        plan.done = 1;
        assert!(
            !plan.valid(),
            "a completed category must have a source revision"
        );
        plan.checkpoints.push(Checkpoint {
            source: Category,
            leader: None,
            revision: [1; 32],
        });
        assert!(plan.valid());
        let mut changed = plan.restart();
        changed.links.clear();
        assert_eq!(
            changed.adjusted(Some(&plan)).done,
            1,
            "changing only future steps preserves completed work"
        );
        plan.rewind_to(0);
        assert_eq!(plan, plan.restart());
    }
}
