//! Source-neutral weight and impedance evidence, with immutable profile and model provenance.
use crate::bodycomp::{self, Algorithm, BodyMetrics, Sex};
use serde::{Deserialize, Serialize};

pub const ALGORITHM_VERSION: &str = "segal_bia_v1";
pub const WU2015_ALGORITHM_VERSION: &str = "wu2015_ffm_v1";
pub const SUN2003_ALGORITHM_VERSION: &str = "sun2003_ffm_tbw_v1";

// Historical version IDs and the original ADC conversion exist only to
// validate saved observations in existing databases and encrypted backups.
const LEGACY_SEGAL: &str = "afu_wl_scale27_bia_v1";
const LEGACY_WU: &str = "afu_wl_scale27_wu2015_ffm_v1";
const LEGACY_SUN: &str = "afu_wl_scale27_sun2003_ffm_tbw_v1";

fn algorithm_version(algorithm: Algorithm, legacy: bool) -> &'static str {
    match (algorithm, legacy) {
        (Algorithm::Segal, false) => ALGORITHM_VERSION,
        (Algorithm::Wu2015, false) => WU2015_ALGORITHM_VERSION,
        (Algorithm::Sun2003, false) => SUN2003_ALGORITHM_VERSION,
        (Algorithm::Segal, true) => LEGACY_SEGAL,
        (Algorithm::Wu2015, true) => LEGACY_WU,
        (Algorithm::Sun2003, true) => LEGACY_SUN,
    }
}

fn valid_grams(grams: u32) -> bool {
    // Domain limits follow the original weight record contract.
    crate::weight::records::valid_kg(f64::from(grams) / 1000.0)
}

fn valid_resistance(value: Option<f64>) -> bool {
    value.is_none_or(|r| {
        r.is_finite() && (bodycomp::MIN_RESISTANCE_OHM..=bodycomp::MAX_RESISTANCE_OHM).contains(&r)
    })
}

fn rounded_2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// A snapshot of the owner's explicitly entered estimating inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserProfile {
    pub height_cm: u16,
    pub age_years: u16,
    pub sex: Sex,
}
impl UserProfile {
    pub fn valid(&self) -> bool {
        (80..=230).contains(&self.height_cm) && (5..=120).contains(&self.age_years)
    }
}

/// An immutable candidate; the host binds it to a session and confirms it.
/// Original grams are retained even when the UI rounds weight to one decimal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    pub weight_grams: u32,
    pub resistance_ohm: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raw_impedances: Vec<f64>,
    pub metrics: Option<BodyMetrics>,
    pub profile: UserProfile,
    pub algorithm_version: String,
}
impl Measurement {
    /// Converts normalized device evidence into a host-owned estimate.
    pub fn from_evidence(
        weight_grams: u32,
        resistance_ohm: Option<f64>,
        profile: &UserProfile,
        algorithm: Algorithm,
    ) -> Option<Self> {
        (profile.valid() && valid_grams(weight_grams) && valid_resistance(resistance_ohm)).then(
            || {
                estimate(
                    weight_grams,
                    resistance_ohm,
                    Vec::new(),
                    profile,
                    algorithm,
                    false,
                )
            },
        )
    }

    /// Recognizes exact historical and current algorithm versions.
    pub fn algorithm(&self) -> Option<Algorithm> {
        match self.algorithm_version.as_str() {
            ALGORITHM_VERSION | LEGACY_SEGAL => Some(Algorithm::Segal),
            WU2015_ALGORITHM_VERSION | LEGACY_WU => Some(Algorithm::Wu2015),
            SUN2003_ALGORITHM_VERSION | LEGACY_SUN => Some(Algorithm::Sun2003),
            _ => None,
        }
    }

    fn legacy(&self) -> bool {
        matches!(
            self.algorithm_version.as_str(),
            LEGACY_SEGAL | LEGACY_WU | LEGACY_SUN
        )
    }

    /// Reestimate original evidence with the original profile, never today's.
    pub fn reestimate(&self, algorithm: Algorithm) -> Option<Self> {
        self.valid().then(|| {
            estimate(
                self.weight_grams,
                self.resistance_ohm,
                self.raw_impedances.clone(),
                &self.profile,
                algorithm,
                self.legacy(),
            )
        })
    }

    pub fn weight_kg(&self) -> f64 {
        f64::from(self.weight_grams) / 1000.0
    }

    pub fn summary(&self) -> MeasurementSummary {
        let estimated_mass = |percent: f64| rounded_2(self.weight_kg() * percent / 100.0);
        MeasurementSummary {
            bmi: bodycomp::bmi(self.weight_kg(), self.profile.height_cm),
            fat_mass_kg: self
                .metrics
                .as_ref()
                .map(|value| estimated_mass(value.body_fat_percent)),
            fat_free_mass_kg: self
                .metrics
                .as_ref()
                .map(|value| estimated_mass(100.0 - value.body_fat_percent)),
            muscle_mass_kg: self
                .metrics
                .as_ref()
                .map(|value| estimated_mass(value.muscle_percent)),
            water_mass_kg: self
                .metrics
                .as_ref()
                .map(|value| estimated_mass(value.water_percent)),
        }
    }
    /// Checks provenance and recomputes derived values, including after restore.
    pub fn valid(&self) -> bool {
        let Some(algorithm) = self.algorithm() else {
            return false;
        };
        self.profile.valid()
            && valid_grams(self.weight_grams)
            && valid_resistance(self.resistance_ohm)
            && (if self.legacy() {
                self.weight_grams <= 0x3ffff
                    && self.raw_impedances.len() <= 5
                    && self.raw_impedances.iter().all(|v| {
                        v.is_finite() && (0.0..=f64::from(u16::MAX)).contains(v) && v.fract() == 0.0
                    })
                    && self.resistance_ohm
                        == legacy_resistance(self.weight_grams, &self.raw_impedances)
            } else {
                self.raw_impedances.is_empty()
            })
            && *self
                == estimate(
                    self.weight_grams,
                    self.resistance_ohm,
                    self.raw_impedances.clone(),
                    &self.profile,
                    algorithm,
                    self.legacy(),
                )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeasurementSummary {
    pub bmi: Option<f64>,
    pub fat_mass_kg: Option<f64>,
    pub fat_free_mass_kg: Option<f64>,
    pub muscle_mass_kg: Option<f64>,
    pub water_mass_kg: Option<f64>,
}

fn legacy_resistance(weight_grams: u32, raw_impedances: &[f64]) -> Option<f64> {
    let weight_kg = f64::from(weight_grams) / 1000.0;
    if raw_impedances.len() == 5 {
        raw_impedances.last().copied()
    } else {
        raw_impedances.first().map(|raw| {
            if *raw >= 1500.0 {
                rounded_2((*raw - 1000.0 - weight_kg * 4.0) / 6.0)
            } else {
                *raw
            }
        })
    }
    .filter(|r| {
        r.is_finite() && (bodycomp::MIN_RESISTANCE_OHM..=bodycomp::MAX_RESISTANCE_OHM).contains(r)
    })
}

fn estimate(
    weight_grams: u32,
    resistance_ohm: Option<f64>,
    raw_impedances: Vec<f64>,
    profile: &UserProfile,
    algorithm: Algorithm,
    legacy: bool,
) -> Measurement {
    let weight_kg = f64::from(weight_grams) / 1000.0;
    let metrics = resistance_ohm.and_then(|r| {
        bodycomp::estimate_with_algorithm(
            weight_kg,
            f64::from(profile.height_cm),
            profile.age_years,
            profile.sex,
            Some(r),
            algorithm,
        )
    });
    Measurement {
        weight_grams,
        resistance_ohm,
        raw_impedances,
        metrics,
        profile: profile.clone(),
        algorithm_version: algorithm_version(algorithm, legacy).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> UserProfile {
        UserProfile {
            height_cm: 170,
            age_years: 23,
            sex: Sex::Male,
        }
    }

    #[test]
    fn normalized_evidence_preserves_precision_and_host_estimates() {
        for algorithm in Algorithm::ALL {
            let reading =
                Measurement::from_evidence(58_050, Some(517.25), &profile(), algorithm).unwrap();
            assert!(reading.valid());
            assert_eq!(reading.weight_kg(), 58.05);
            assert_eq!(reading.resistance_ohm, Some(517.25));
            assert_eq!(
                reading.metrics,
                bodycomp::estimate_with_algorithm(
                    58.05,
                    170.0,
                    23,
                    Sex::Male,
                    Some(517.25),
                    algorithm
                )
            );
            assert_eq!(
                reading.reestimate(Algorithm::Segal).unwrap().profile,
                profile()
            );
            let mut altered = reading.clone();
            altered.metrics = None;
            if reading.metrics.is_some() {
                assert!(!altered.valid());
            }
        }
        assert!(Measurement::from_evidence(0, None, &profile(), Algorithm::Segal).is_none());
        for bad in [f64::NAN, f64::INFINITY, 1.0, 65_535.0] {
            assert!(
                Measurement::from_evidence(58_050, Some(bad), &profile(), Algorithm::Segal)
                    .is_none()
            );
        }
        let weight_only =
            Measurement::from_evidence(58_050, None, &profile(), Algorithm::Segal).unwrap();
        assert!(weight_only.valid());
        assert!(weight_only.metrics.is_none());
    }

    #[test]
    fn inapplicable_algorithms_keep_exact_evidence_without_fabricated_estimates() {
        for (algorithm, age) in [(Algorithm::Wu2015, 76), (Algorithm::Sun2003, 95)] {
            let profile = UserProfile {
                age_years: age,
                ..profile()
            };
            let observation =
                Measurement::from_evidence(58_050, Some(517.0), &profile, algorithm).unwrap();
            assert!(observation.valid());
            assert!(observation.metrics.is_none());
            assert_eq!(observation.resistance_ohm, Some(517.0));
            assert_eq!(observation.reestimate(algorithm), Some(observation.clone()));
            let mut fabricated = observation.clone();
            fabricated.metrics = observation.reestimate(Algorithm::Segal).unwrap().metrics;
            assert!(!fabricated.valid());
            assert!(fabricated.reestimate(Algorithm::Segal).is_none());
        }
    }

    #[test]
    fn normalized_versions_and_derived_values_cannot_be_relabelled() {
        for algorithm in Algorithm::ALL {
            let valid =
                Measurement::from_evidence(58_050, Some(517.0), &profile(), algorithm).unwrap();
            for other in Algorithm::ALL
                .into_iter()
                .filter(|other| *other != algorithm)
            {
                let mut altered = valid.clone();
                altered.algorithm_version = algorithm_version(other, false).into();
                assert!(!altered.valid());
                assert!(altered.reestimate(other).is_none());
            }
            let mut altered = valid.clone();
            altered.profile.height_cm = 175;
            assert!(!altered.valid());
            let mut altered = valid.clone();
            altered.metrics.as_mut().unwrap().body_fat_percent += 0.1;
            assert!(!altered.valid());
            let mut altered = valid.clone();
            altered.raw_impedances.push(517.0);
            assert!(!altered.valid());
        }
        assert!(
            Measurement::from_evidence(
                58_050,
                Some(517.0),
                &UserProfile {
                    height_cm: 0,
                    ..profile()
                },
                Algorithm::Segal
            )
            .is_none()
        );
    }

    #[test]
    fn historical_version_and_raw_evidence_are_validated_exactly() {
        let json = r#"{"weight_grams":58050,"resistance_ohm":517.0,"raw_impedances":[517.0,472.0],"metrics":{"body_fat_percent":11.8,"muscle_percent":83.7,"water_percent":61.7,"resistance_ohm":517.0,"model":"segal_3a_male_lt20"},"profile":{"height_cm":170,"age_years":23,"sex":"male"},"algorithm_version":"afu_wl_scale27_bia_v1"}"#;
        let reading: Measurement = serde_json::from_str(json).unwrap();
        assert!(reading.valid());
        assert_eq!(serde_json::to_string(&reading).unwrap(), json);
        let mut tampered = reading.clone();
        tampered.raw_impedances[0] = 518.0;
        assert!(!tampered.valid());
        let mut invalid = reading.clone();
        invalid.algorithm_version = "unknown".into();
        assert!(!invalid.valid());
        assert_eq!(
            reading
                .reestimate(Algorithm::Wu2015)
                .unwrap()
                .raw_impedances,
            reading.raw_impedances
        );
        assert_eq!(
            reading
                .reestimate(Algorithm::Wu2015)
                .unwrap()
                .algorithm_version,
            LEGACY_WU
        );
    }
}
