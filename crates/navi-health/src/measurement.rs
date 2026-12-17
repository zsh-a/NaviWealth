//! Source-neutral weight and impedance evidence, with immutable profile and model provenance.
use crate::bodycomp::{self, Algorithm, BodyMetrics, Sex};
use serde::{Deserialize, Serialize};

pub const ALGORITHM_VERSION: &str = "segal_bia_v1";
pub const WU2015_ALGORITHM_VERSION: &str = "wu2015_ffm_v1";
pub const SUN2003_ALGORITHM_VERSION: &str = "sun2003_ffm_tbw_v1";

fn algorithm_version(algorithm: Algorithm) -> &'static str {
    match algorithm {
        Algorithm::Segal => ALGORITHM_VERSION,
        Algorithm::Wu2015 => WU2015_ALGORITHM_VERSION,
        Algorithm::Sun2003 => SUN2003_ALGORITHM_VERSION,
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
#[serde(deny_unknown_fields)]
pub struct Measurement {
    pub weight_grams: u32,
    pub resistance_ohm: Option<f64>,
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
        (profile.valid() && valid_grams(weight_grams) && valid_resistance(resistance_ohm))
            .then(|| estimate(weight_grams, resistance_ohm, profile, algorithm))
    }

    /// Recognizes exact algorithm versions.
    pub fn algorithm(&self) -> Option<Algorithm> {
        match self.algorithm_version.as_str() {
            ALGORITHM_VERSION => Some(Algorithm::Segal),
            WU2015_ALGORITHM_VERSION => Some(Algorithm::Wu2015),
            SUN2003_ALGORITHM_VERSION => Some(Algorithm::Sun2003),
            _ => None,
        }
    }

    /// Reestimate original evidence with the original profile, never today's.
    pub fn reestimate(&self, algorithm: Algorithm) -> Option<Self> {
        self.valid().then(|| {
            estimate(
                self.weight_grams,
                self.resistance_ohm,
                &self.profile,
                algorithm,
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
        Self::from_evidence(
            self.weight_grams,
            self.resistance_ohm,
            &self.profile,
            algorithm,
        )
        .as_ref()
            == Some(self)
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

fn estimate(
    weight_grams: u32,
    resistance_ohm: Option<f64>,
    profile: &UserProfile,
    algorithm: Algorithm,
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
        metrics,
        profile: profile.clone(),
        algorithm_version: algorithm_version(algorithm).into(),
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
                altered.algorithm_version = algorithm_version(other).into();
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
            altered.algorithm_version = "unknown".into();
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
}
