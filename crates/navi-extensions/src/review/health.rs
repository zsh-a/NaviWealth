use super::*;
fn nonnegative(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

impl ReviewHealthStats {
    pub(super) fn check(&self, days: u32) -> Result<(), String> {
        if self.logged_days > days
            || self.weight_days > days
            || self.recovery.measured_days > days
            || self.recovery.burned_days > self.recovery.measured_days
            || self.three_meal_days > self.logged_days
            || self.logged_average.is_some() != (self.logged_days > 0)
            || self.three_meal_average.is_some() != (self.three_meal_days > 0)
            || self.recovery.burned_kcal.is_some() != (self.recovery.burned_days > 0)
            || self.weight_change_kg.is_some_and(|v| !v.is_finite())
        {
            return Err("Review health aggregates disagree with observed day counts".into());
        }
        for avg in [
            self.three_meal_average.as_ref(),
            self.logged_average.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if ![avg.kcal, avg.protein_g, avg.carbs_g, avg.fat_g]
                .into_iter()
                .all(nonnegative)
            {
                return Err("invalid Review nutrition average".into());
            }
        }
        let metrics = [
            self.recovery.sleep_seconds,
            self.recovery.sleep_score,
            self.recovery.resting_hr,
            self.recovery.hrv_ms,
            self.recovery.body_battery_high,
            self.recovery.steps,
            self.recovery.stress_avg,
            self.recovery.burned_kcal,
        ];
        if metrics
            .into_iter()
            .flatten()
            .any(|value| !nonnegative(value))
            || (self.recovery.measured_days == 0 && metrics.iter().any(Option::is_some))
        {
            return Err("invalid Review recovery average or missing measurement count".into());
        }
        Ok(())
    }
}

impl ReviewHealth {
    pub(super) fn check(&self, from: Date, to: Date, previous_days: u32) -> Result<(), String> {
        if self
            .goal_kcal
            .is_some_and(|goal| !goal.is_finite() || goal <= 0.0)
        {
            return Err("invalid Review daily energy goal".into());
        }
        let current_days = span_days(from, to);
        self.current.check(current_days)?;
        self.previous.check(previous_days)?;
        if self.daily.len() != current_days as usize
            || self.daily.iter().filter(|d| d.three_meals).count()
                != self.current.three_meal_days as usize
            || self.daily.iter().any(|d| d.three_meals && d.kcal.is_none())
            || self.daily.iter().filter(|day| day.kcal.is_some()).count()
                != self.current.logged_days as usize
            || self
                .daily
                .iter()
                .filter(|day| day.weight_kg.is_some())
                .count()
                != self.current.weight_days as usize
        {
            return Err(
                "Review daily observations must cover the selected dates and agree with day counts"
                    .into(),
            );
        }
        for (index, day) in self.daily.iter().enumerate() {
            if civil(&day.day) != Some(day_shift(from, index as i64)?)
                || day.kcal.is_some_and(|v| !nonnegative(v))
                || day.weight_kg.is_some_and(|v| !crate::health::weight(v))
            {
                return Err("invalid Review daily observation or date".into());
            }
        }
        Ok(())
    }
}

impl ReviewWeightTrend {
    pub(super) fn check(&self, days: u8, end: Date) -> Result<(), String> {
        let first = day_shift(end, 1 - i64::from(days))?;
        if civil(&self.from) != Some(first)
            || civil(&self.to) != Some(end)
            || self.points.len() != usize::from(days)
            || self.goal_kg.is_some_and(|kg| !crate::health::weight(kg))
        {
            return Err(
                "Review weight trend must cover trailing selected days and valid goal".into(),
            );
        }
        for (index, point) in self.points.iter().enumerate() {
            if civil(&point.day) != Some(day_shift(first, index as i64)?)
                || point.kg.is_some_and(|kg| !crate::health::weight(kg))
                || point.trend_kg.is_some_and(|kg| !crate::health::weight(kg))
            {
                return Err("invalid Review weight observation or trend date".into());
            }
        }

        let recent = day_shift(end, -89)?;
        let last_raw = self.points.iter().rev().find(|point| point.kg.is_some());
        match (&self.latest, last_raw) {
            (Some(latest), Some(point))
                if latest.day == point.day
                    && Some(latest.kg) == point.kg
                    && crate::health::weight(latest.kg) => {}
            (Some(latest), None)
                if civil(&latest.day).is_some_and(|day| (recent..first).contains(&day))
                    && crate::health::weight(latest.kg) => {}
            (None, None) => {}
            _ => return Err("latest Review weight does not match trailing observations".into()),
        }
        let last_trend = self.points.iter().rev().find_map(|point| point.trend_kg);
        let expected_delta = self
            .goal_kg
            .zip(last_trend)
            .map(|(goal, trend)| trend - goal);
        match (self.goal_delta_kg, expected_delta) {
            (Some(delta), Some(expected))
                if delta.is_finite() && (delta - expected).abs() <= 1e-6 => {}
            (None, None) => {}
            _ => {
                return Err(
                    "Review trend-to-goal delta disagrees with latest trend and goal".into(),
                );
            }
        }
        if let Some(change) = self.change_kg {
            let expected = self
                .points
                .first()
                .and_then(|point| point.trend_kg)
                .zip(self.points.last().and_then(|point| point.trend_kg))
                .map(|(start, end)| ((end - start) * 10.0).round() / 10.0);
            if !change.is_finite()
                || expected.is_none_or(|expected| (change - expected).abs() > 1e-6)
                || self
                    .points
                    .windows(7)
                    .any(|window| window.iter().all(|point| point.kg.is_none()))
            {
                return Err("Review weight change disagrees with trend endpoints".into());
            }
        }

        let mut algorithms = std::collections::BTreeMap::new();
        let mut previous_day = None;
        if self.fat.len() > usize::from(days) {
            return Err("too many Review body-fat readings".into());
        }
        for reading in &self.fat {
            let day = civil(&reading.day).ok_or("invalid body-fat day")?;
            if !(first..=end).contains(&day)
                || previous_day.is_some_and(|previous| day <= previous)
                || reading.algorithm > 89
                || !bounded_text(&reading.label, 80, false)
                || !reading.percent.is_finite()
                || !(3.0..=60.0).contains(&reading.percent)
                || algorithms
                    .insert(reading.algorithm, reading.label.as_str())
                    .is_some_and(|label| label != reading.label)
            {
                return Err(
                    "invalid or unordered Review body-fat observation or algorithm label".into(),
                );
            }
            previous_day = Some(day);
        }
        Ok(())
    }
}

impl ReviewRecoveryCounts {
    pub(super) fn check(&self, recovery: &ReviewRecovery) -> Result<(), String> {
        if self.burned_kcal != recovery.burned_days
            || [
                (self.sleep_seconds, recovery.sleep_seconds),
                (self.sleep_score, recovery.sleep_score),
                (self.resting_hr, recovery.resting_hr),
                (self.hrv_ms, recovery.hrv_ms),
                (self.body_battery_high, recovery.body_battery_high),
                (self.steps, recovery.steps),
                (self.stress_avg, recovery.stress_avg),
                (self.burned_kcal, recovery.burned_kcal),
            ]
            .into_iter()
            .any(|(count, average)| {
                count > recovery.measured_days || (count > 0) != average.is_some()
            })
        {
            return Err(
                "Review recovery counts disagree with measured days or metric averages".into(),
            );
        }
        Ok(())
    }
}

impl ReviewWearableSync {
    pub(crate) fn check(&self) -> Result<(), String> {
        if let Self::Syncing {
            progress: Some(progress),
        } = self
            && (progress.total == 0 || progress.completed > progress.total)
        {
            return Err("invalid Garmin sync progress".into());
        }
        Ok(())
    }
}

impl ReviewWearableDetail {
    pub(super) fn check(&self, health: &ReviewHealth) -> Result<(), String> {
        self.state.check()?;
        self.current_counts.check(&health.current.recovery)?;
        self.previous_counts.check(&health.previous.recovery)
    }
}

impl ReviewBodyDetail {
    pub fn check(&self, manifest: &Manifest, today: &str) -> Result<(), String> {
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_health_details()?;
        spec.check_selection(&self.selection)?;
        check_body_days(self.days)?;
        let (from, end, previous_days) = check_spans(
            self.selection,
            &self.current,
            &self.previous,
            &self.previous_full,
            civil(today).ok_or("invalid Review origin day")?,
        )?;
        self.health.check(from, end, previous_days)?;
        self.trend.check(self.days, end)?;
        for day in &self.health.daily {
            if let Some(point) = self.trend.points.iter().find(|point| point.day == day.day)
                && point.kg != day.weight_kg
            {
                return Err("Review period and weight trend disagree on measured weight".into());
            }
        }
        self.garmin.check(&self.health)
    }
}

impl ReviewDiningGroup {
    fn totals(&self) -> Result<(u64, i128), String> {
        let total = flow_amount(&self.minor)?;
        let n = i128::from(self.meals);
        if total < 0
            || total > n * i128::from(i64::MAX)
            || self.mean_minor.as_deref().map(amount).transpose()?
                != (n != 0).then(|| (total + n / 2) / n)
            || [self.mean_kcal, self.mean_protein_g]
                .iter()
                .any(|v| v.is_some() != (n > 0) || v.is_some_and(|x| !nonnegative(x)))
        {
            return Err("invalid dining sample or mean".into());
        }
        Ok((self.meals.into(), total))
    }
}

fn combined<'a>(
    groups: impl IntoIterator<Item = &'a ReviewDiningGroup>,
) -> Result<(u64, i128), String> {
    groups
        .into_iter()
        .try_fold((0, 0), |(count, total), group| {
            let (n, v) = group.totals()?;
            Ok((count + n, total + v))
        })
}

impl ReviewDining {
    pub(super) fn check(&self, from: Date, to: Date) -> Result<(), String> {
        if self.pending_meals
            > self
                .current
                .logged_meals
                .saturating_sub(self.current.all.meals)
        {
            return Err("too many pending meal links".into());
        }
        for period in [&self.current, &self.previous] {
            let all = period.all.totals()?;
            let delivery = period.delivery.totals()?;
            if period.all.meals > period.logged_meals
                || delivery.0 > all.0
                || delivery.1 > all.1
                || combined(&period.slots)? != all
                || combined([&period.weekdays, &period.weekends])? != all
            {
                return Err("inconsistent dining groups".into());
            }
        }
        let mut previous = None;
        for row in &self.days {
            let day = civil(&row.day).ok_or("invalid dining day")?;
            if !(from..=to).contains(&day)
                || previous.is_some_and(|last| last >= day)
                || row.linked.meals == 0
            {
                return Err("unexpected dining date or empty sample".into());
            }
            previous = Some(day);
        }
        if combined(self.days.iter().map(|d| &d.linked))? != self.current.all.totals()? {
            return Err("dining days disagree with period".into());
        }
        Ok(())
    }
}
