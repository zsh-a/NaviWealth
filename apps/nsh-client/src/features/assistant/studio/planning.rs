//! Owner-driven execution. A committed report or explicit skip advances the cursor.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    #[default]
    Top,
    Increased,
    Decreased,
}

/// Each child reads one earlier result. Step names are unique, so a link
/// remains unambiguous when independent steps move around it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub step: Dimension,
    pub from: Dimension,
    #[serde(default)]
    pub when: When,
}

impl Link {
    pub fn valid(&self, steps: &[Dimension]) -> bool {
        let Some(i) = steps.iter().position(|s| *s == self.step) else {
            return false;
        };
        match self.when {
            When::Top => {
                !self.step.health()
                    && matches!(self.from, Dimension::Category | Dimension::Merchant)
                    && steps[..i].contains(&self.from)
            }
            _ => steps[..i].last() == Some(&self.from),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub source: Dimension,
    pub leader: Option<Focus>,
    /// None when either period has no observations, or the values are equal.
    #[serde(default)]
    change: Option<When>,
    revision: [u8; 32],
}

impl Checkpoint {
    fn from_report(report: &Report) -> Result<Self, String> {
        let (a, b) = (&report.now, &report.before);
        let change = if a.count == 0 || b.count == 0 {
            None
        } else {
            let comparison = if report.request.group.health() {
                // Compare recorded-day means without rounding either period.
                (i128::from(a.value) * b.count as i128)
                    .cmp(&(i128::from(b.value) * a.count as i128))
            } else {
                a.value.cmp(&b.value)
            };
            match comparison {
                std::cmp::Ordering::Greater => Some(When::Increased),
                std::cmp::Ordering::Less => Some(When::Decreased),
                std::cmp::Ordering::Equal => None,
            }
        };
        Ok(Self {
            change,
            source: report.request.group,
            leader: report.leader.clone(),
            revision: report.revision.ok_or("analysis_source")?,
        })
    }

    fn valid(&self, currency: Currency) -> bool {
        if self.change == Some(When::Top) {
            return false;
        }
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
            when: Default::default(),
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
            change: None,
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
    #[serde(default)]
    pub skipped: Vec<Dimension>,
}
impl Plan {
    pub fn link(&self, step: Dimension) -> Option<Link> {
        self.links.iter().find(|l| l.step == step).copied()
    }

    fn matches(&self, link: Link) -> bool {
        self.checkpoint(link.from).is_some_and(|p| match link.when {
            When::Top => p.leader.is_some(),
            when => p.change == Some(when),
        })
    }
    pub fn unmet(&self) -> bool {
        self.steps
            .get(self.done)
            .and_then(|s| self.link(*s))
            .is_some_and(|l| l.when != When::Top && !self.matches(l))
    }

    fn checkpoint(&self, source: Dimension) -> Option<&Checkpoint> {
        self.checkpoints.iter().find(|p| p.source == source)
    }

    pub fn prerequisite(&self) -> Option<&Checkpoint> {
        let link = self.link(*self.steps.get(self.done)?)?;
        self.checkpoint(link.from)
            .filter(|_| link.when == When::Top)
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
                .all(|&step| self.link(step) == old.link(step))
        {
            self.done = old.done;
            self.anchor = old.anchor;
            self.checkpoints = old.checkpoints.clone();
            self.skipped = old.skipped.clone();
        }
        self
    }
    pub fn rewind(&mut self) {
        self.rewind_to(self.done.saturating_sub(1));
    }
    pub fn rewind_to(&mut self, index: usize) {
        self.done = self.done.min(index);
        self.skipped
            .retain(|step| self.steps[..self.done].contains(step));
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
            skipped: vec![],
            checkpoints: vec![],
        }
    }
    pub(super) fn valid(&self) -> bool {
        !self.title.trim().is_empty()
            && self.title.len() <= 240
            && (1..=Dimension::ALL.len()).contains(&self.steps.len())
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
                l.valid(&self.steps)
                    && (l.when == When::Top || !self.links.iter().any(|other| other.from == l.step))
                    && !self.links[..i].iter().any(|prev| prev.step == l.step)
            })
            && (self.done == 0) == self.anchor.is_none()
            && self.checkpoints.len() + self.skipped.len() <= self.done
            && self.checkpoints.iter().enumerate().all(|(i, p)| {
                !self.skipped.contains(&p.source)
                    && self.steps[..self.done].contains(&p.source)
                    && !self.checkpoints[..i]
                        .iter()
                        .any(|other| other.source == p.source)
                    && p.valid(self.currency)
            })
            && self.links.iter().all(|l| {
                !self.steps[..self.done].contains(&l.from) || self.checkpoint(l.from).is_some()
            })
            && self.skipped.iter().enumerate().all(|(i, s)| {
                self.steps[..self.done].contains(s)
                    && !self.skipped[..i].contains(s)
                    && self.link(*s).is_some_and(|l| l.when != When::Top)
            })
            && self.steps[..self.done].iter().all(|step| {
                self.link(*step)
                    .is_none_or(|link| self.matches(link) != self.skipped.contains(step))
            })
    }
    pub fn restart(&self) -> Self {
        Self {
            done: 0,
            anchor: None,
            skipped: vec![],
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
            reduce_percent: None,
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
        while let Some(link) = self.link(node) {
            ancestors.push((link, self.checkpoint(link.from).ok_or("invalid_plan")?));
            node = link.from;
        }
        let original = request.spending.clone();
        if !ancestors.is_empty() {
            request.spending = if node.health() {
                Spending::default()
            } else {
                self.spending.clone()
            };
        }
        for (link, saved) in ancestors.into_iter().rev() {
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
            if link.when != When::Top {
                // Conditions decide eligibility, never carry a narrowed population.
                request.spending = original.clone();
                break;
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

// A blank topic has no thread yet, so Main is also a valid source.
pub(crate) fn routine_sources() -> impl Iterator<Item = ThreadSummary> {
    let current = selected_thread();
    thread_list()
        .into_iter()
        .filter(move |topic| Some(&topic.id) != current.as_ref() && topic.active_segment.is_some())
}

/// Read only saved templates, never messages, drafts or previous findings.
pub fn other_routines() -> Result<Vec<(String, Plan)>, String> {
    let topics = routine_sources();
    local(|c| {
        let mut query = c
            .prepare(
                "SELECT json_extract(body,'$.workspace.routines')
            FROM assistant_composers WHERE session_id=?1",
            )
            .map_err(|_| "assistant_storage")?;
        let mut output = Vec::new();
        for topic in topics {
            let Some(head) = &topic.active_segment else {
                continue;
            };
            let data: Option<String> = query
                .query_row([head], |r| r.get(0))
                .map_err(|_| "assistant_storage")?;
            let Some(data) = data else { continue };
            let plans: Vec<Plan> = serde_json::from_str(&data).map_err(|_| "invalid_plan")?;
            for plan in plans {
                if !plan.valid() {
                    return Err("invalid_plan".into());
                }
                let template = plan.restart();
                if !output.iter().any(|(_, p)| p == &template) {
                    output.push((
                        if topic.main {
                            copy("Main", "主对话")
                        } else {
                            topic.title.clone()
                        },
                        template,
                    ));
                }
            }
        }
        Ok(output)
    })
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
            let prior = s
                .workspace
                .lens
                .as_ref()
                .filter(|l| l.source == "report" && args["reset"] != true);
            let mut fields = if prior.is_none() {
                context::spending_defaults(&s, args)?
            } else {
                args.clone()
            };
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
        skipped: vec![],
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
    progress(false)
}
pub fn skip() -> Result<(), String> {
    progress(true)
}
fn progress(skip: bool) -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the current task", "请等待任务结束"));
    }
    let mut s = current().ok_or("session_missing")?;
    if is_archived_segment() {
        return Err(copy("Return to latest messages", "请先返回最新消息"));
    }
    let p = s.workspace.plan.as_mut().ok_or("plan_missing")?;
    p.anchor.get_or_insert_with(clock::today);
    let request = p.next()?;
    if p.unmet() != skip {
        return Err(copy("Review the condition again", "请重新核对条件"));
    }
    p.done += 1;
    if skip {
        p.skipped.push(request.group);
        local(|c| store::save_session(c, &s))?;
    } else {
        let report = request.calculate()?;
        p.checkpoints.push(Checkpoint::from_report(&report)?);
        append(&mut s, Exhibit::Report(report))?;
    }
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
    fn conditional_reviews_compare_means_only_for_health_and_require_two_periods() {
        let day: Day = "2026-12-12".parse().unwrap();
        let mut report = Report {
            nutrition: None,
            request: Request {
                reduce_percent: None,
                current: Span { from: day, to: day },
                previous: Span {
                    from: day.plus_days(-1),
                    to: day.plus_days(-1),
                },
                currency: Currency::CNY,
                group: Dimension::Steps,
                spending: Spending::default(),
            },
            now: Total {
                count: 3,
                value: 15002,
            },
            before: Total {
                count: 2,
                value: 10002,
            },
            groups: Vec::new(),
            group_count: 0,
            leader: None,
            revision: Some([1; 32]),
        };
        let change = |report: &Report| Checkpoint::from_report(report).unwrap().change;
        assert_eq!(change(&report), Some(When::Decreased));
        report.request.group = Dimension::Day;
        assert_eq!(change(&report), Some(When::Increased));
        report.before = Total::default();
        assert_eq!(change(&report), None);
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
            skipped: vec![],
            checkpoints: vec![],
        };
        for (step, from) in [
            (Merchant, Merchant),
            (Category, Merchant),
            (Sleep, Category),
            (Day, Sleep),
            (Account, Category),
        ] {
            plan.links = vec![Link {
                when: Default::default(),
                step,
                from,
            }];
            assert!(!plan.valid(), "{step:?} from {from:?}");
        }
        plan.links = vec![
            Link {
                when: Default::default(),
                step: Merchant,
                from: Category,
            },
            Link {
                when: Default::default(),
                step: Day,
                from: Merchant,
            },
        ];
        assert!(plan.valid());
        plan.links.push(Link {
            when: Default::default(),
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
            change: None,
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
