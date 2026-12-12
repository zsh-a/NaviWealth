use super::*;
impl ReviewEvent {
    pub(super) fn check(&self, days: u32) -> Result<(), String> {
        ReviewEventRef {
            owner: self.owner.clone(),
            kind: self.kind.clone(),
        }
        .check()?;
        if !bounded_text(&self.name, 40, false)
            || !bounded_text(&self.owner_name, 80, false)
            || self.daily.len() != days as usize
            || !bounded_text(&self.unit, 160, true)
            || amount(&self.current)? < 0
            || amount(&self.previous)? < 0
        {
            return Err("invalid Review event summary".into());
        }
        let mut sum = 0i128;
        for day in &self.daily {
            let value = amount(day)?;
            if value < 0 {
                return Err("negative Review event day value".into());
            }
            sum += value;
        }
        if sum != amount(&self.current)? {
            return Err("Review event daily values disagree with current total".into());
        }
        Ok(())
    }
}

impl ReviewEvents {
    pub(super) fn check(&self, days: u32) -> Result<(), String> {
        if self.items.len() != self.total.min(24) as usize {
            return Err("Review event count and bounded projection disagree".into());
        }
        let mut ids = BTreeSet::new();
        for item in &self.items {
            item.check(days)?;
            if !ids.insert((&item.owner, &item.kind)) {
                return Err("duplicate Review event identity".into());
            }
        }
        Ok(())
    }
}

impl ReviewEventRef {
    pub fn check(&self) -> Result<(), String> {
        if !crate::valid_extension_id(&self.owner)
            || !crate::valid_extension_id(&self.kind)
            || self.kind.len() > 32
        {
            return Err("invalid Review event namespace or kind".into());
        }
        Ok(())
    }
}

pub(crate) fn valid_review_event_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl ReviewEventQuery {
    pub(crate) fn check(&self, spec: &ReviewSpec) -> Result<(), String> {
        spec.check_event_details()?;
        match self {
            Self::Kinds { page } => page.check(),
            Self::Records { event, day, page } => {
                event.check()?;
                if day.as_ref().is_some_and(|day| civil(day).is_none()) {
                    return Err("invalid Review event day filter".into());
                }
                page.check()
            }
            Self::SleepAssociation { event } => {
                spec.check_event_associations()?;
                event.check()
            }
        }
    }
}

fn check_event_value_spec(
    event: &ReviewEventRef,
    name: &str,
    value: &ValueSpec,
    pinned: bool,
) -> Result<(), String> {
    event.check()?;
    RecordKind {
        id: event.kind.clone(),
        name: name.into(),
        value: value.clone(),
        pinned,
    }
    .check()
}

impl ReviewEventKindRow {
    pub(super) fn check(
        &self,
        selection: ReviewSelection,
        days: u32,
        previous_days: u32,
    ) -> Result<(), String> {
        self.event.check(days)?;
        check_event_value_spec(
            &ReviewEventRef {
                owner: self.event.owner.clone(),
                kind: self.event.kind.clone(),
            },
            &self.event.name,
            &self.value,
            self.pinned,
        )?;
        if self.pinned && self.archived {
            return Err("archived Review event kind cannot be pinned".into());
        }
        if selection.period == ReviewPeriod::Week
            && matches!(self.value, ValueSpec::Occurrence | ValueSpec::Scale)
            && (amount(&self.event.previous)? > i128::from(previous_days)
                || self
                    .event
                    .daily
                    .iter()
                    .any(|day| !matches!(day.as_str(), "0" | "1")))
        {
            return Err("weekly event occurrence/scale counts recorded days".into());
        }
        let step = match &self.value {
            ValueSpec::Quantity { unit, step } => {
                if &self.event.unit != unit {
                    return Err("Review event quantity unit differs from its definition".into());
                }
                Some(*step)
            }
            ValueSpec::Duration { step_minutes } => Some(*step_minutes),
            _ => None,
        };
        if let Some(step) = step {
            let divisor = i128::from(step);
            if amount(&self.event.previous)? % divisor != 0
                || self
                    .event
                    .daily
                    .iter()
                    .any(|day| amount(day).is_ok_and(|n| n % divisor != 0))
            {
                return Err("Review event counts disagree with declared amount steps".into());
            }
        }
        Ok(())
    }
}

impl ReviewSleepAssociation {
    pub(super) fn check(&self, days: u32) -> Result<(), String> {
        // The native source measures seconds as u32; preserve its actual
        // nonzero measurements even when a provider reports unusually long
        // sleep. The rounded mean can be 0 for very short measurements.
        const MAX_NATIVE_MINUTES: u32 = ((u32::MAX as u64 + 30) / 60) as u32;
        let (logged, other) = match self {
            Self::Complete {
                logged_days,
                other_days,
                logged_minutes,
                other_minutes,
            } => {
                if *logged_days < 2
                    || *other_days < 2
                    || *logged_minutes > MAX_NATIVE_MINUTES
                    || *other_minutes > MAX_NATIVE_MINUTES
                {
                    return Err("Review sleep association needs at least two measured days per group and bounded means".into());
                }
                (*logged_days, *other_days)
            }
            Self::Insufficient {
                logged_days,
                other_days,
            } => {
                if *logged_days >= 2 && *other_days >= 2 {
                    return Err("insufficient Review sleep association has enough samples".into());
                }
                (*logged_days, *other_days)
            }
        };
        if u64::from(logged) + u64::from(other) > u64::from(days) {
            return Err("Review sleep association sample counts exceed selected days".into());
        }
        Ok(())
    }
}

impl ReviewEventDetail {
    pub fn check(&self, manifest: &Manifest, today: &str) -> Result<(), String> {
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_event_details()?;
        spec.check_selection(&self.selection)?;
        let (from, to, previous_days) = check_spans(
            self.selection,
            &self.current,
            &self.previous,
            &self.previous_full,
            civil(today).ok_or("invalid Review origin day")?,
        )?;
        let days = span_days(from, to);
        match &self.detail {
            ReviewEventDetailValue::Kinds { page } => {
                page.check()?;
                let mut ids = BTreeSet::new();
                for row in &page.items {
                    row.check(self.selection, days, previous_days)?;
                    if !ids.insert((&row.event.owner, &row.event.kind)) {
                        return Err("duplicate Review event kind identity".into());
                    }
                }
            }
            ReviewEventDetailValue::Records {
                event,
                day,
                owner_name,
                name,
                value,
                page,
            } => {
                check_event_value_spec(event, name, value, false)?;
                if !bounded_text(owner_name, 80, false)
                    || day.as_ref().is_some_and(|day| {
                        !civil(day).is_some_and(|date| (from..=to).contains(&date))
                    })
                {
                    return Err("invalid Review event record owner or day filter".into());
                }
                page.check()?;
                let mut ids = BTreeSet::new();
                for row in &page.items {
                    if !valid_review_event_id(&row.id)
                        || !ids.insert(&row.id)
                        || !civil(&row.day).is_some_and(|date| (from..=to).contains(&date))
                        || day.as_ref().is_some_and(|day| day != &row.day)
                        || !crate::record_query::exact_time(&row.time)
                        || !bounded_text(&row.owner_name, 80, false)
                        || !bounded_text(&row.name, 40, false)
                        || !value.accepts(row.value)
                    {
                        return Err(
                            "invalid Review event record identity, provenance, date or value"
                                .into(),
                        );
                    }
                }
            }
            ReviewEventDetailValue::SleepAssociation {
                event,
                owner_name,
                name,
                observation,
            } => {
                spec.check_event_associations()?;
                event.check()?;
                if !bounded_text(owner_name, 80, false) || !bounded_text(name, 40, false) {
                    return Err("invalid Review event association identity".into());
                }
                observation.check(days)?;
            }
        }
        Ok(())
    }
}
