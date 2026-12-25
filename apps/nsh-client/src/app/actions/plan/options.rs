//! Only public, non-secret preferences cross this boundary. A plan snapshots
//! one field, never profiles, credentials or the rest of the preferences row.
use super::*;
use crate::appearance::{Appearance, Theme, VisualEffects};
use navi_health::bodycomp::{Algorithm, Sex};
use preferences::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Setting {
    Budget,
    Appearance,
    Theme,
    Effects,
    Calories,
    WeightGoal,
    Height,
    PhotoDetail,
    BirthDate,
    Sex,
    ScaleAlgorithm,
}

impl Setting {
    pub const ALL: [Self; 11] = [
        Self::Budget,
        Self::Appearance,
        Self::Theme,
        Self::Effects,
        Self::Calories,
        Self::WeightGoal,
        Self::Height,
        Self::PhotoDetail,
        Self::BirthDate,
        Self::Sex,
        Self::ScaleAlgorithm,
    ];

    pub fn title(self) -> String {
        let (en, zh) = match self {
            Self::BirthDate => ("Date of birth · YYYY-MM-DD", "出生日期 · YYYY-MM-DD"),
            Self::Sex => ("Profile sex", "身体资料 · 性别"),
            Self::ScaleAlgorithm => ("Future scale measurements", "新测量的体脂估算算法"),
            Self::Budget => ("Monthly budget · CNY", "月预算 · 元"),
            Self::Appearance => ("Appearance", "外观"),
            Self::Theme => ("Theme", "主题"),
            Self::Effects => ("Visual effects", "视觉效果"),
            Self::Calories => ("Daily energy · kcal", "每日热量 · 千卡"),
            Self::WeightGoal => ("Weight goal · kg", "目标体重 · 千克"),
            Self::Height => ("Height · cm", "身高 · 厘米"),
            Self::PhotoDetail => ("Detailed photos", "保留照片细节"),
        };
        copy(en, zh)
    }
    pub fn choices(self) -> &'static [&'static str] {
        match self {
            Self::Appearance => &["system", "light", "dark"],
            Self::Theme => &["iris", "jade", "parchment", "terracotta", "graphite"],
            Self::Effects => &["simple", "frosted", "liquid"],
            Self::PhotoDetail => &["on", "off"],
            Self::Sex => &["male", "female", ""],
            Self::ScaleAlgorithm => &["segal", "wu2015", "sun2003"],
            _ => &[],
        }
    }
    pub fn display(self, value: &str) -> String {
        match (self, value) {
            (_, "") => copy("Not set", "未设置"),
            (Self::Theme, id) => Theme::ALL
                .into_iter()
                .find(|t| t.id() == id)
                .map_or_else(|| id.into(), |t| t.label().to_owned()),
            (Self::Sex, "male") => copy("Male", "男"),
            (Self::Sex, "female") => copy("Female", "女"),
            (Self::ScaleAlgorithm, "segal") => "Segal".into(),
            (Self::ScaleAlgorithm, "wu2015") => copy("Wu 2015 · experimental", "Wu 2015 · 实验性"),
            (Self::ScaleAlgorithm, "sun2003") => {
                copy("Sun 2003 · experimental", "Sun 2003 · 实验性")
            }
            (_, "light") => copy("Light", "浅色"),
            (_, "dark") => copy("Dark", "深色"),
            (_, "system") => copy("Follow system", "跟随系统"),
            (_, "on") => copy("On", "开启"),
            (_, "off") => copy("Off", "关闭"),
            (_, "simple") => copy("Simple", "简约"),
            (_, "frosted") => copy("Frosted", "磨砂"),
            (_, "liquid") => copy("Liquid", "流光"),
            _ => value.into(),
        }
    }

    pub fn current(self) -> String {
        if self == Self::Budget {
            return finance::monthly_budget()
                .map(money::format)
                .unwrap_or_default();
        }
        preferences::with(|s| self.read(s))
    }
    fn read(self, s: &Settings) -> String {
        match self {
            Self::BirthDate => s.birth_date.map(|d| d.to_string()).unwrap_or_default(),
            Self::Sex => match s.sex {
                Some(Sex::Male) => "male",
                Some(Sex::Female) => "female",
                None => "",
            }
            .into(),
            Self::ScaleAlgorithm => s.scale_algorithm.id().into(),
            Self::Appearance => match s.appearance {
                Appearance::System => "system",
                Appearance::Dark => "dark",
                Appearance::Light => "light",
            }
            .into(),
            Self::Theme => s.theme.id().into(),
            Self::Effects => match s.visual_effects {
                VisualEffects::Simple => "simple",
                VisualEffects::Frosted => "frosted",
                VisualEffects::Liquid => "liquid",
            }
            .into(),
            Self::Calories => s.goal_kcal.map(|v| v.to_string()).unwrap_or_default(),
            Self::Height => s.height_cm.map(|v| v.to_string()).unwrap_or_default(),
            Self::WeightGoal => s.goal_kg.map(|v| v.to_string()).unwrap_or_default(),
            Self::PhotoDetail => if s.photo_detail { "on" } else { "off" }.into(),
            Self::Budget => unreachable!("ledger preference"),
        }
    }
    pub(super) fn assign(self, s: &mut Settings, value: &str) -> Result<(), String> {
        let bad = "invalid_preference";
        match self {
            Self::BirthDate => {
                s.birth_date = if value.is_empty() {
                    None
                } else {
                    Some(value.parse().map_err(|_| bad)?)
                }
            }
            Self::Sex => {
                s.sex = match value {
                    "male" => Some(Sex::Male),
                    "female" => Some(Sex::Female),
                    "" => None,
                    _ => return Err(bad.into()),
                }
            }
            Self::ScaleAlgorithm => s.scale_algorithm = Algorithm::from_id(value).ok_or(bad)?,
            Self::Appearance => {
                s.appearance = match value {
                    "system" => Appearance::System,
                    "dark" => Appearance::Dark,
                    "light" => Appearance::Light,
                    _ => return Err(bad.into()),
                }
            }
            Self::Theme => {
                s.theme = Theme::ALL
                    .into_iter()
                    .find(|t| t.id() == value)
                    .ok_or(bad)?
            }
            Self::Effects => {
                s.visual_effects = match value {
                    "simple" => VisualEffects::Simple,
                    "frosted" => VisualEffects::Frosted,
                    "liquid" => VisualEffects::Liquid,
                    _ => return Err(bad.into()),
                }
            }
            Self::PhotoDetail => {
                s.photo_detail = match value {
                    "on" => true,
                    "off" => false,
                    _ => return Err(bad.into()),
                }
            }
            Self::Calories => {
                s.goal_kcal = if value.is_empty() {
                    None
                } else {
                    Some(
                        value
                            .parse()
                            .ok()
                            .filter(|v| preferences::GOAL_RANGE.contains(v))
                            .ok_or(bad)?,
                    )
                }
            }
            Self::Height => {
                s.height_cm = if value.is_empty() {
                    None
                } else {
                    Some(
                        value
                            .parse()
                            .ok()
                            .filter(|v| preferences::HEIGHT_RANGE.contains(v))
                            .ok_or(bad)?,
                    )
                }
            }
            Self::WeightGoal => {
                use navi_health::weight::records::{rounded, valid_kg};
                s.goal_kg = if value.is_empty() {
                    None
                } else {
                    Some(
                        value
                            .parse()
                            .ok()
                            .filter(|v| valid_kg(*v) && rounded(*v) == *v)
                            .ok_or(bad)?,
                    )
                };
            }
            Self::Budget => return Err(bad.into()),
        }
        Ok(())
    }

    pub fn canonical(self, value: &str) -> Result<String, String> {
        if self == Self::Budget {
            return Ok(budget(value)?.map(money::format).unwrap_or_default());
        }
        let mut s = Settings::default();
        self.assign(&mut s, value)?;
        Ok(self.read(&s))
    }

    pub fn save(
        self,
        tx: &rusqlite::Transaction<'_>,
        before: &str,
        after: &str,
    ) -> Result<(), String> {
        if self == Self::BirthDate
            && !after.is_empty()
            && after
                .parse()
                .ok()
                .and_then(|d| preferences::age_on(d, clock::today()))
                .is_none()
        {
            return Err(copy("Check the date of birth.", "请核对出生日期。"));
        }
        let stale = || {
            copy(
                "This setting changed. Review it again.",
                "设置已变化，请重新核对。",
            )
        };
        if self == Self::Budget {
            if repository::monthly_budget(tx).map_err(|_| stale())? != budget(before)? {
                return Err(stale());
            }
            return crate::features::finance::ledger::write_budget(tx, budget(after)?)
                .map_err(|_| stale());
        }
        preferences::edit_in(tx, |s| {
            if self.read(s) != before {
                return Err(stale());
            }
            let initial = preferences::targets(s);
            self.assign(s, after)?;
            preferences::sync_targets(tx, initial, preferences::targets(s))
        })
    }
}
pub(super) fn budget(s: &str) -> Result<Option<i64>, String> {
    if s.is_empty() {
        return Ok(None);
    }
    money::parse(s, false)
        .filter(|v| repository::valid_budget(*v))
        .map(Some)
        .ok_or_else(|| "invalid_budget".into())
}

pub(crate) fn read_settings(args: &Value) -> Result<Value, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Query {
        keys: Vec<Setting>,
    }
    let query: Query = serde_json::from_value(args.clone()).map_err(|_| "invalid_setting")?;
    if !(1..=Setting::ALL.len()).contains(&query.keys.len()) {
        return Err("invalid_setting".into());
    }
    Ok(Value::Array(
        query
            .keys
            .into_iter()
            .map(|key| serde_json::json!({"key":key,"value":key.current(),"choices":key.choices()}))
            .collect(),
    ))
}
