//! Manifest-owned private tables. The app persists this validated value in
//! the extension's isolated namespace; no SQL, foreign tables or implicit
//! writes are exposed through the script API.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Page, PageRequest, io::civil, valid_extension_id};

pub const MAX_PRIVATE_BYTES: usize = 1024 * 1024;
pub const MAX_PRIVATE_ROWS: usize = 2048;
pub const MAX_PRIVATE_ROW_BYTES: usize = 3 * 1024;
pub const MAX_PRIVATE_OPERATIONS: usize = 32;

const MAX_TABLES: usize = 16;
const MAX_FIELDS: usize = 32;
const MAX_INDEXES: usize = 8;
const MAX_INDEX_FIELDS: usize = 4;
const MAX_MIGRATIONS: usize = 16;
const MAX_MIGRATION_STEPS: usize = 64;
const SAFE_INTEGER: i64 = 9_007_199_254_740_991;

/// Native-validated field values. Decimal strings preserve exact fractional
/// digits and never pass through the JavaScript floating-point number type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PrivateFieldType {
    Text,
    Integer,
    Boolean,
    Day,
    Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateField {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: PrivateFieldType,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateIndex {
    pub name: String,
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateTable {
    pub name: String,
    pub fields: Vec<PrivateField>,
    pub indexes: Vec<PrivateIndex>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateMigration {
    pub from: u32,
    pub steps: Vec<PrivateMigrationStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum PrivateMigrationStep {
    RenameTable {
        from: String,
        to: String,
    },
    RenameField {
        table: String,
        from: String,
        to: String,
    },
    /// The field type comes from the new schema, not from a migration's data.
    AddField {
        table: String,
        field: String,
        value: Value,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateSchema {
    pub version: u32,
    pub tables: Vec<PrivateTable>,
    /// Each entry upgrades one prior version directly to this definition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub migrations: Vec<PrivateMigration>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateRow {
    pub id: String,
    pub values: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum PrivateOperation {
    Insert { table: String, row: PrivateRow },
    Update { table: String, row: PrivateRow },
    Delete { table: String, id: String },
}

/// This result echoes the query, including its page request and index prefix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateRowsResult {
    pub table: String,
    #[serde(deserialize_with = "crate::io::required_nullable")]
    pub index: Option<String>,
    pub equals: Map<String, Value>,
    pub descending: bool,
    pub page: Page<PrivateRow>,
}

/// Persisted state contains the installed schema definition, not executable
/// or future migration declarations, and only this extension's own rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateDatabase {
    pub schema: PrivateSchema,
    pub tables: BTreeMap<String, Vec<PrivateRow>>,
}

fn identity(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 180
        && value.trim() == value
        && !value.chars().any(char::is_control)
}

fn unique_names<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    names
        .into_iter()
        .all(|name| valid_extension_id(name) && seen.insert(name))
}

fn decimal_parts(value: &str) -> Option<(bool, &str, &str)> {
    let (negative, value) = value
        .strip_prefix('-')
        .map_or((false, value), |v| (true, v));
    let (whole, fraction) = match value.split_once('.') {
        Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
        Some(_) => return None,
        None => (value, ""),
    };
    if whole.is_empty()
        || (whole.len() > 1 && whole.starts_with('0'))
        || fraction.len() > 18
        || whole.len() + fraction.len() > 38
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let fraction = fraction.trim_end_matches('0');
    if negative && whole == "0" && fraction.is_empty() {
        return None;
    }
    Some((negative, whole, fraction))
}

fn decimal_cmp(left: &str, right: &str) -> Ordering {
    let (ln, lw, lf) = decimal_parts(left).expect("validated decimal");
    let (rn, rw, rf) = decimal_parts(right).expect("validated decimal");
    match (ln, rn) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => {
            let abs = lw
                .len()
                .cmp(&rw.len())
                .then_with(|| lw.cmp(rw))
                .then_with(|| lf.cmp(rf));
            if ln { abs.reverse() } else { abs }
        }
    }
}

impl PrivateField {
    pub(crate) fn accepts(&self, value: Option<&Value>) -> bool {
        let Some(value) = value.filter(|v| !v.is_null()) else {
            return self.optional;
        };
        match self.kind {
            PrivateFieldType::Text => value
                .as_str()
                .is_some_and(|v| v.chars().count() <= 256 && !v.chars().any(char::is_control)),
            PrivateFieldType::Integer => value
                .as_i64()
                .is_some_and(|v| (-SAFE_INTEGER..=SAFE_INTEGER).contains(&v)),
            PrivateFieldType::Boolean => value.is_boolean(),
            PrivateFieldType::Day => value.as_str().is_some_and(|v| civil(v).is_some()),
            PrivateFieldType::Decimal => value.as_str().is_some_and(|v| decimal_parts(v).is_some()),
        }
    }

    pub(crate) fn compare(&self, left: Option<&Value>, right: Option<&Value>) -> Ordering {
        match (
            left.filter(|v| !v.is_null()),
            right.filter(|v| !v.is_null()),
        ) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(left), Some(right)) => match self.kind {
                PrivateFieldType::Text => left.as_str().cmp(&right.as_str()),
                PrivateFieldType::Integer => left.as_i64().cmp(&right.as_i64()),
                PrivateFieldType::Boolean => left.as_bool().cmp(&right.as_bool()),
                PrivateFieldType::Day => civil(left.as_str().expect("validated day"))
                    .cmp(&civil(right.as_str().expect("validated day"))),
                PrivateFieldType::Decimal => decimal_cmp(
                    left.as_str().expect("validated decimal"),
                    right.as_str().expect("validated decimal"),
                ),
            },
        }
    }
}

impl PrivateTable {
    pub(crate) fn field(&self, name: &str) -> Option<&PrivateField> {
        self.fields.iter().find(|field| field.name == name)
    }

    pub(crate) fn index(&self, name: &str) -> Option<&PrivateIndex> {
        self.indexes.iter().find(|index| index.name == name)
    }

    fn check(&self) -> Result<(), String> {
        if !valid_extension_id(&self.name)
            || !(1..=MAX_FIELDS).contains(&self.fields.len())
            || !unique_names(self.fields.iter().map(|field| field.name.as_str()))
            || self.indexes.len() > MAX_INDEXES
            || !unique_names(self.indexes.iter().map(|index| index.name.as_str()))
        {
            return Err("invalid private table, field or index declaration".into());
        }
        for index in &self.indexes {
            if !(1..=MAX_INDEX_FIELDS).contains(&index.fields.len())
                || !unique_names(index.fields.iter().map(String::as_str))
                || index.fields.iter().any(|name| self.field(name).is_none())
            {
                return Err("private index must use 1–4 unique declared fields".into());
            }
        }
        Ok(())
    }

    fn check_row(&self, row: &PrivateRow) -> Result<(), String> {
        if !identity(&row.id)
            || row.values.keys().any(|name| self.field(name).is_none())
            || self
                .fields
                .iter()
                .any(|field| !field.accepts(row.values.get(&field.name)))
            || !serde_json::to_vec(row).is_ok_and(|bytes| bytes.len() <= MAX_PRIVATE_ROW_BYTES)
        {
            return Err("invalid private row identity, fields or size".into());
        }
        Ok(())
    }

    fn check_query<'a>(
        &'a self,
        index: Option<&str>,
        equals: &Map<String, Value>,
        page: &PageRequest,
    ) -> Result<Option<&'a PrivateIndex>, String> {
        page.check()?;
        let Some(name) = index else {
            if !equals.is_empty() {
                return Err("private equality filters require a declared index".into());
            }
            return Ok(None);
        };
        let index = self.index(name).ok_or("unknown private index")?;
        if equals.len() > index.fields.len()
            || index.fields[..equals.len()].iter().any(|key| {
                !equals.get(key).is_some_and(|value| {
                    self.field(key)
                        .is_some_and(|field| field.accepts(Some(value)))
                })
            })
        {
            return Err("private equality filters must match a typed index prefix".into());
        }
        Ok(Some(index))
    }

    fn matches(&self, row: &PrivateRow, equals: &Map<String, Value>) -> bool {
        equals.iter().all(|(key, value)| {
            self.field(key)
                .expect("validated query field")
                .compare(row.values.get(key), Some(value))
                == Ordering::Equal
        })
    }

    fn compare_rows(
        &self,
        left: &PrivateRow,
        right: &PrivateRow,
        index: Option<&PrivateIndex>,
        descending: bool,
    ) -> Ordering {
        let mut order = Ordering::Equal;
        if let Some(index) = index {
            for name in &index.fields {
                order = self
                    .field(name)
                    .expect("validated index field")
                    .compare(left.values.get(name), right.values.get(name));
                if order != Ordering::Equal {
                    break;
                }
            }
        }
        let order = order.then_with(|| left.id.cmp(&right.id));
        if descending { order.reverse() } else { order }
    }
}

impl PrivateSchema {
    pub fn table(&self, name: &str) -> Option<&PrivateTable> {
        self.tables.iter().find(|table| table.name == name)
    }

    /// Normalize only definition order; index column order remains significant.
    fn definition(&self) -> Self {
        let mut result = self.clone();
        result.migrations.clear();
        result.tables.sort_by(|a, b| a.name.cmp(&b.name));
        for table in &mut result.tables {
            table.fields.sort_by(|a, b| a.name.cmp(&b.name));
            table.indexes.sort_by(|a, b| a.name.cmp(&b.name));
        }
        result
    }

    pub fn definition_eq(&self, other: &Self) -> bool {
        self.definition() == other.definition()
    }

    pub fn check(&self) -> Result<(), String> {
        if self.version == 0
            || !(1..=MAX_TABLES).contains(&self.tables.len())
            || !unique_names(self.tables.iter().map(|table| table.name.as_str()))
            || self.migrations.len() > MAX_MIGRATIONS
        {
            return Err("invalid private schema version, tables or migrations".into());
        }
        for table in &self.tables {
            table.check()?;
        }
        let mut versions = BTreeSet::new();
        for migration in &self.migrations {
            if migration.from == 0
                || migration.from >= self.version
                || !versions.insert(migration.from)
                || migration.steps.len() > MAX_MIGRATION_STEPS
            {
                return Err("invalid private migration source or step count".into());
            }
            for step in &migration.steps {
                let valid = match step {
                    PrivateMigrationStep::RenameTable { from, to } => {
                        valid_extension_id(from) && from != to && self.table(to).is_some()
                    }
                    PrivateMigrationStep::RenameField { table, from, to } => {
                        valid_extension_id(from)
                            && from != to
                            && self.table(table).and_then(|t| t.field(to)).is_some()
                    }
                    PrivateMigrationStep::AddField {
                        table,
                        field,
                        value,
                    } => self
                        .table(table)
                        .and_then(|t| t.field(field))
                        .is_some_and(|f| f.accepts(Some(value))),
                };
                if !valid {
                    return Err("private migration step must target a declared definition".into());
                }
            }
        }
        Ok(())
    }

    pub fn check_query(
        &self,
        table: &str,
        index: Option<&str>,
        equals: &Map<String, Value>,
        page: &PageRequest,
    ) -> Result<(), String> {
        self.table(table)
            .ok_or("unknown private table")?
            .check_query(index, equals, page)?;
        Ok(())
    }

    pub fn check_operations(&self, operations: &[PrivateOperation]) -> Result<(), String> {
        if !(1..=MAX_PRIVATE_OPERATIONS).contains(&operations.len()) {
            return Err("private transaction must contain 1–32 operations".into());
        }
        for op in operations {
            match op {
                PrivateOperation::Insert { table, row }
                | PrivateOperation::Update { table, row } => {
                    self.table(table)
                        .ok_or("unknown private table")?
                        .check_row(row)?;
                }
                PrivateOperation::Delete { table, id } => {
                    if self.table(table).is_none() || !identity(id) {
                        return Err("invalid private delete table or identity".into());
                    }
                }
            }
        }
        Ok(())
    }
}

impl PrivateRowsResult {
    pub fn check(&self, schema: &PrivateSchema) -> Result<(), String> {
        schema.check()?;
        let table = schema
            .table(&self.table)
            .ok_or("unknown private response table")?;
        let index = table.check_query(self.index.as_deref(), &self.equals, &self.page.request())?;
        self.page.check()?;
        if self.page.total > MAX_PRIVATE_ROWS as u32 {
            return Err("private response exceeds namespace row quota".into());
        }
        let mut seen = BTreeSet::new();
        let mut previous = None;
        for row in &self.page.items {
            table.check_row(row)?;
            if !seen.insert(&row.id)
                || !table.matches(row, &self.equals)
                || previous.is_some_and(|left| {
                    table.compare_rows(left, row, index, self.descending) == Ordering::Greater
                })
            {
                return Err(
                    "private response violates identity, equality filter or index order".into(),
                );
            }
            previous = Some(row);
        }
        Ok(())
    }
}

impl PrivateDatabase {
    pub fn new(schema: PrivateSchema) -> Result<Self, String> {
        schema.check()?;
        let schema = schema.definition();
        let tables = schema
            .tables
            .iter()
            .map(|table| (table.name.clone(), Vec::new()))
            .collect();
        let db = Self { schema, tables };
        db.check()?;
        Ok(db)
    }

    pub fn matches_schema(&self, target: &PrivateSchema) -> bool {
        self.schema.definition_eq(target)
    }

    pub fn check(&self) -> Result<(), String> {
        self.schema.check()?;
        if !self.schema.migrations.is_empty()
            || self.tables.len() != self.schema.tables.len()
            || self.tables.values().map(Vec::len).sum::<usize>() > MAX_PRIVATE_ROWS
        {
            return Err(
                "private namespace exceeds its row quota or has invalid persisted schema".into(),
            );
        }
        for table in &self.schema.tables {
            let rows = self
                .tables
                .get(&table.name)
                .ok_or("missing declared private table")?;
            let mut ids = BTreeSet::new();
            for row in rows {
                table.check_row(row)?;
                if !ids.insert(&row.id) {
                    return Err("duplicate private row identity".into());
                }
            }
        }
        if !serde_json::to_vec(self).is_ok_and(|bytes| bytes.len() <= MAX_PRIVATE_BYTES) {
            return Err("private namespace exceeds its byte quota".into());
        }
        Ok(())
    }

    pub fn query(
        &self,
        table: &str,
        index: Option<&str>,
        equals: &Map<String, Value>,
        page: &PageRequest,
        descending: bool,
    ) -> Result<PrivateRowsResult, String> {
        self.check()?;
        let definition = self.schema.table(table).ok_or("unknown private table")?;
        let ordering = definition.check_query(index, equals, page)?;
        let mut rows = self
            .tables
            .get(table)
            .expect("validated table")
            .iter()
            .filter(|row| definition.matches(row, equals))
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| definition.compare_rows(a, b, ordering, descending));
        let total = u32::try_from(rows.len()).map_err(|_| "private row count exceeds limit")?;
        let items = rows
            .into_iter()
            .skip(page.offset as usize)
            .take(usize::from(page.limit))
            .cloned()
            .collect();
        Ok(PrivateRowsResult {
            table: table.into(),
            index: index.map(str::to_owned),
            equals: equals.clone(),
            descending,
            page: Page {
                offset: page.offset,
                limit: page.limit,
                total,
                items,
            },
        })
    }

    /// Every operation is applied to a private candidate. Errors return the
    /// original database untouched; insert/update/delete never upsert.
    pub fn transact(&self, operations: &[PrivateOperation]) -> Result<Self, String> {
        self.check()?;
        self.schema.check_operations(operations)?;
        let mut next = self.clone();
        for op in operations {
            match op {
                PrivateOperation::Insert { table, row } => {
                    let rows = next.tables.get_mut(table).expect("validated table");
                    if rows.iter().any(|prior| prior.id == row.id) {
                        return Err("private insert identity already exists".into());
                    }
                    rows.push(row.clone());
                }
                PrivateOperation::Update { table, row } => {
                    let prior = next
                        .tables
                        .get_mut(table)
                        .expect("validated table")
                        .iter_mut()
                        .find(|prior| prior.id == row.id)
                        .ok_or("private update identity is absent")?;
                    *prior = row.clone();
                }
                PrivateOperation::Delete { table, id } => {
                    let rows = next.tables.get_mut(table).expect("validated table");
                    let position = rows
                        .iter()
                        .position(|row| row.id == *id)
                        .ok_or("private delete identity is absent")?;
                    rows.remove(position);
                }
            }
        }
        next.check()?;
        Ok(next)
    }

    /// Only monotonic, non-destructive schema evolution is permitted. Renames
    /// move both definitions and data; required additions need an explicit,
    /// typed default. New optional fields may stay absent on old rows.
    pub fn migrate(&self, target: &PrivateSchema) -> Result<Self, String> {
        self.check()?;
        target.check()?;
        if target.version < self.schema.version {
            return Err("private schema downgrade is not supported".into());
        }
        if target.version == self.schema.version {
            return if self.matches_schema(target) {
                Ok(self.clone())
            } else {
                Err("private schema version cannot change its definition".into())
            };
        }
        let mut next = self.clone();
        if let Some(migration) = target
            .migrations
            .iter()
            .find(|m| m.from == self.schema.version)
        {
            for step in &migration.steps {
                next.apply_step(step, target)?;
            }
        }
        for old in &next.schema.tables {
            let table = target
                .table(&old.name)
                .ok_or("private migration would remove a table")?;
            for field in &old.fields {
                if table.field(&field.name) != Some(field) {
                    return Err("private migration would remove or change an existing field".into());
                }
            }
            if table
                .fields
                .iter()
                .any(|field| old.field(&field.name).is_none() && !field.optional)
            {
                return Err(
                    "new required private fields need an explicit default migration".into(),
                );
            }
        }
        for table in &target.tables {
            next.tables.entry(table.name.clone()).or_default();
        }
        next.schema = target.definition();
        next.check()?;
        Ok(next)
    }

    fn apply_step(
        &mut self,
        step: &PrivateMigrationStep,
        target: &PrivateSchema,
    ) -> Result<(), String> {
        match step {
            PrivateMigrationStep::RenameTable { from, to } => {
                if self.schema.table(to).is_some() {
                    return Err("private table rename destination already exists".into());
                }
                let table = self
                    .schema
                    .tables
                    .iter_mut()
                    .find(|t| t.name == *from)
                    .ok_or("private table rename source is absent")?;
                let rows = self
                    .tables
                    .remove(from)
                    .ok_or("private table rename source data is absent")?;
                table.name = to.clone();
                self.tables.insert(to.clone(), rows);
            }
            PrivateMigrationStep::RenameField { table, from, to } => {
                let definition = self
                    .schema
                    .tables
                    .iter_mut()
                    .find(|t| t.name == *table)
                    .ok_or("private field rename table is absent")?;
                if definition.field(to).is_some() {
                    return Err("private field rename destination already exists".into());
                }
                let field = definition
                    .fields
                    .iter_mut()
                    .find(|f| f.name == *from)
                    .ok_or("private field rename source is absent")?;
                field.name = to.clone();
                for index in &mut definition.indexes {
                    for name in &mut index.fields {
                        if name == from {
                            *name = to.clone();
                        }
                    }
                }
                for row in self
                    .tables
                    .get_mut(table)
                    .ok_or("private field rename data is absent")?
                {
                    if let Some(value) = row.values.remove(from) {
                        row.values.insert(to.clone(), value);
                    }
                }
            }
            PrivateMigrationStep::AddField {
                table,
                field,
                value,
            } => {
                let descriptor = target
                    .table(table)
                    .and_then(|t| t.field(field))
                    .ok_or("private migration default field is undeclared")?;
                let definition = self
                    .schema
                    .tables
                    .iter_mut()
                    .find(|t| t.name == *table)
                    .ok_or("private default field table is absent")?;
                if definition.field(field).is_some() {
                    return Err("private default field already exists".into());
                }
                if !descriptor.accepts(Some(value)) {
                    return Err("invalid private migration default".into());
                }
                definition.fields.push(descriptor.clone());
                for row in self
                    .tables
                    .get_mut(table)
                    .ok_or("private default field data is absent")?
                {
                    row.values.insert(field.clone(), value.clone());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema() -> PrivateSchema {
        serde_json::from_value(json!({
            "version":1,
            "tables":[{"name":"tasks","fields":[
                {"name":"day","type":"day"},{"name":"title","type":"text"},
                {"name":"done","type":"boolean"},{"name":"count","type":"integer"},
                {"name":"amount","type":"decimal","optional":true}
            ],"indexes":[
                {"name":"by-day","fields":["day","amount"]},
                {"name":"by-count","fields":["count"]},
                {"name":"by-done","fields":["done"]},
                {"name":"by-title","fields":["title"]}
            ]}]
        }))
        .unwrap()
    }

    fn row(id: &str, amount: Option<&str>, count: i64) -> PrivateRow {
        let mut values = Map::from_iter([
            ("day".into(), json!("2026-12-06")),
            ("title".into(), json!(id)),
            ("done".into(), json!(count > 0)),
            ("count".into(), json!(count)),
        ]);
        if let Some(amount) = amount {
            values.insert("amount".into(), json!(amount));
        }
        PrivateRow {
            id: id.into(),
            values,
        }
    }

    fn insert(row: PrivateRow) -> PrivateOperation {
        PrivateOperation::Insert {
            table: "tasks".into(),
            row,
        }
    }

    fn db() -> PrivateDatabase {
        PrivateDatabase::new(schema())
            .unwrap()
            .transact(&[
                insert(row("b", Some("2.00"), 2)),
                insert(row("a", Some("10"), 10)),
                insert(row("c", Some("-0.1"), -1)),
                insert(row("d", Some("2"), 2)),
                insert(row("e", None, 0)),
            ])
            .unwrap()
    }

    fn equals(values: Value) -> Map<String, Value> {
        serde_json::from_value(values).unwrap()
    }
    const PAGE: PageRequest = PageRequest {
        offset: 0,
        limit: 16,
    };

    #[test]
    fn schema_and_rows_validate_exact_types_bounds_and_declarations() {
        let schema = schema();
        let mut invalid = serde_json::to_value(&schema).unwrap();
        for (path, value) in [
            ("/version", json!(0)),
            ("/tables/0/name", json!("bad/name")),
            ("/tables/0/fields/0/name", json!("title")),
            ("/tables/0/indexes/0/fields", json!(["not-declared"])),
            ("/tables/0/indexes/0/fields", json!(["day", "day"])),
            ("/tables/0/indexes/0/fields", json!([])),
            ("/tables/0/indexes/0/name", json!("by-count")),
        ] {
            let mut changed = invalid.clone();
            *changed.pointer_mut(path).unwrap() = value;
            let changed: PrivateSchema = serde_json::from_value(changed).unwrap();
            assert!(changed.check().is_err(), "{path}");
        }
        invalid["tables"][0]["fields"][0]["type"] = json!("float");
        assert!(serde_json::from_value::<PrivateSchema>(invalid).is_err());
        let table = schema.table("tasks").unwrap();
        let good = row("task", Some("12.50"), 2);
        assert!(table.check_row(&good).is_ok());
        let mut changed = good.clone();
        changed.values.remove("title");
        assert!(table.check_row(&changed).is_err());
        for (key, value) in [
            ("title", json!(null)),
            ("title", json!("字".repeat(257))),
            ("title", json!("line\nbreak")),
            ("day", json!("2026-2-3")),
            ("day", json!("2026-02-30")),
            ("done", json!(1)),
            ("count", json!(9_007_199_254_740_992i64)),
            ("count", json!(1.2)),
            ("amount", json!(12.5)),
            ("amount", json!("01.2")),
            ("amount", json!("1.")),
            ("amount", json!("+1")),
            ("amount", json!("-0.00")),
            ("amount", json!("1e2")),
            ("amount", json!("9".repeat(39))),
            ("unknown", json!(true)),
        ] {
            let mut changed = good.clone();
            changed.values.insert(key.into(), value);
            assert!(table.check_row(&changed).is_err(), "{key}");
        }
        let mut changed = good.clone();
        changed.values.insert("amount".into(), Value::Null);
        assert!(table.check_row(&changed).is_ok());
        changed.values.remove("amount");
        assert!(table.check_row(&changed).is_ok());
        let mut changed = good;
        changed.id = " ".into();
        assert!(table.check_row(&changed).is_err());

        let mut wide = schema.clone();
        let table = &mut wide.tables[0];
        for n in 0..4 {
            table.fields.push(PrivateField {
                name: format!("text-{n}"),
                kind: PrivateFieldType::Text,
                optional: true,
            });
        }
        let mut oversized = row("wide", None, 0);
        for n in 0..4 {
            oversized
                .values
                .insert(format!("text-{n}"), json!("字".repeat(256)));
        }
        assert!(wide.check().is_ok());
        assert!(wide.table("tasks").unwrap().check_row(&oversized).is_err());
    }

    #[test]
    fn query_has_typed_prefix_filters_and_deterministic_pages() {
        let db = db();
        let filter = equals(json!({"day":"2026-12-06"}));
        let ids = |result: &PrivateRowsResult| {
            result
                .page
                .items
                .iter()
                .map(|row| row.id.clone())
                .collect::<Vec<_>>()
        };
        let ordered = db
            .query("tasks", Some("by-day"), &filter, &PAGE, false)
            .unwrap();
        assert_eq!(ids(&ordered), ["e", "c", "b", "d", "a"]);
        assert_eq!(ordered.page.total, 5);
        assert!(ordered.check(&db.schema).is_ok());
        let reverse = db
            .query("tasks", Some("by-day"), &filter, &PAGE, true)
            .unwrap();
        assert_eq!(ids(&reverse), ["a", "d", "b", "c", "e"]);
        let page = PageRequest {
            offset: 2,
            limit: 2,
        };
        let part = db
            .query("tasks", Some("by-day"), &filter, &page, false)
            .unwrap();
        assert_eq!(part.page.request(), page);
        assert_eq!(ids(&part), ["b", "d"]);
        assert_eq!(part.page.total, 5);
        let prefix = equals(json!({"day":"2026-12-06","amount":"2.000"}));
        let same = db
            .query("tasks", Some("by-day"), &prefix, &PAGE, false)
            .unwrap();
        assert_eq!(ids(&same), ["b", "d"]);
        let missing = db
            .query(
                "tasks",
                Some("by-day"),
                &equals(json!({"day":"2026-12-06","amount":null})),
                &PAGE,
                false,
            )
            .unwrap();
        assert_eq!(ids(&missing), ["e"]);

        let empty = Map::new();
        assert_eq!(
            ids(&db.query("tasks", None, &empty, &PAGE, false).unwrap()),
            ["a", "b", "c", "d", "e"]
        );
        assert_eq!(
            ids(&db
                .query("tasks", Some("by-count"), &empty, &PAGE, false)
                .unwrap()),
            ["c", "e", "b", "d", "a"]
        );
        assert_eq!(
            ids(&db
                .query("tasks", Some("by-done"), &empty, &PAGE, false)
                .unwrap()),
            ["c", "e", "a", "b", "d"]
        );
        assert!(db.query("tasks", None, &filter, &PAGE, false).is_err());
        assert!(
            db.query("tasks", Some("missing"), &empty, &PAGE, false)
                .is_err()
        );
        assert!(
            db.query(
                "tasks",
                Some("by-day"),
                &equals(json!({"amount":"2"})),
                &PAGE,
                false
            )
            .is_err()
        );
        assert!(
            db.query(
                "tasks",
                Some("by-day"),
                &equals(json!({"day":4})),
                &PAGE,
                false
            )
            .is_err()
        );
        assert!(
            db.query(
                "tasks",
                Some("by-day"),
                &equals(json!({"day":"2026-12-06","title":"b"})),
                &PAGE,
                false
            )
            .is_err()
        );

        let mut bad = ordered.clone();
        bad.page.items.swap(1, 2);
        assert!(bad.check(&db.schema).is_err());
        let mut bad = ordered.clone();
        bad.page.items[1] = bad.page.items[0].clone();
        assert!(bad.check(&db.schema).is_err());
        let mut bad = ordered;
        bad.equals = equals(json!({"day":"2026-12-05"}));
        assert!(bad.check(&db.schema).is_err());
        let past = db
            .query(
                "tasks",
                None,
                &empty,
                &PageRequest {
                    offset: u32::MAX,
                    limit: 16,
                },
                false,
            )
            .unwrap();
        assert!(past.page.items.is_empty());
        let mut bad = past;
        bad.page.total = MAX_PRIVATE_ROWS as u32 + 1;
        assert!(bad.check(&db.schema).is_err());
    }

    #[test]
    fn transaction_is_atomic_and_never_upserts() {
        let initial = db();
        let old = initial.clone();
        let invalid = PrivateOperation::Update {
            table: "tasks".into(),
            row: row("absent", None, 0),
        };
        assert!(
            initial
                .transact(&[insert(row("new", None, 0)), invalid])
                .is_err()
        );
        assert_eq!(initial, old);
        assert!(initial.transact(&[insert(row("a", None, 0))]).is_err());
        assert!(
            initial
                .transact(&[PrivateOperation::Delete {
                    table: "tasks".into(),
                    id: "absent".into()
                }])
                .is_err()
        );
        let update = PrivateOperation::Update {
            table: "tasks".into(),
            row: row("b", None, 1),
        };
        let next = initial
            .transact(&[
                update,
                PrivateOperation::Delete {
                    table: "tasks".into(),
                    id: "e".into(),
                },
                insert(row("new", Some("0"), 0)),
            ])
            .unwrap();
        assert_eq!(initial, old);
        let b = next.tables["tasks"]
            .iter()
            .find(|row| row.id == "b")
            .unwrap();
        assert!(
            !b.values.contains_key("amount"),
            "whole-row replacement, not a patch"
        );
        assert!(!next.tables["tasks"].iter().any(|row| row.id == "e"));
        assert!(next.tables["tasks"].iter().any(|row| row.id == "new"));
        let ops = (0..33)
            .map(|i| insert(row(&format!("new-{i}"), None, 0)))
            .collect::<Vec<_>>();
        assert!(next.transact(&ops).is_err());
        assert!(next.transact(&[]).is_err());
    }

    #[test]
    fn namespace_enforces_row_and_byte_quotas() {
        let schema = schema();
        let mut rows = PrivateDatabase::new(schema.clone()).unwrap();
        *rows.tables.get_mut("tasks").unwrap() = (0..MAX_PRIVATE_ROWS)
            .map(|n| row(&format!("r-{n}"), None, 0))
            .collect();
        assert!(rows.check().is_ok());
        assert!(rows.transact(&[insert(row("overflow", None, 0))]).is_err());
        assert_eq!(rows.tables["tasks"].len(), MAX_PRIVATE_ROWS);
        rows.tables
            .get_mut("tasks")
            .unwrap()
            .push(row("overflow", None, 0));
        assert!(rows.check().is_err());

        let mut wide = schema;
        for n in 0..2 {
            wide.tables[0].fields.push(PrivateField {
                name: format!("text-{n}"),
                kind: PrivateFieldType::Text,
                optional: true,
            });
        }
        let mut bytes = PrivateDatabase::new(wide).unwrap();
        *bytes.tables.get_mut("tasks").unwrap() = (0..700)
            .map(|n| {
                let mut row = row(&format!("b-{n}"), None, 0);
                for i in 0..2 {
                    row.values
                        .insert(format!("text-{i}"), json!("字".repeat(256)));
                }
                row
            })
            .collect();
        assert!(
            bytes.tables["tasks"].iter().all(|r| bytes
                .schema
                .table("tasks")
                .unwrap()
                .check_row(r)
                .is_ok())
        );
        assert!(bytes.check().is_err());
    }

    #[test]
    fn migration_preserves_schema_fields_rows_and_explicit_defaults() {
        let old = db();
        let target:PrivateSchema=serde_json::from_value(json!({
            "version":2,"tables":[
                {"name":"checklist","fields":[
                    {"name":"day","type":"day"},{"name":"label","type":"text"},
                    {"name":"done","type":"boolean"},{"name":"count","type":"integer"},
                    {"name":"amount","type":"decimal","optional":true},
                    {"name":"required-note","type":"text"},{"name":"optional-note","type":"text","optional":true}
                ],"indexes":[{"name":"by-day","fields":["day","label"]}]},
                {"name":"settings","fields":[{"name":"enabled","type":"boolean"}],"indexes":[]}
            ],
            "migrations":[{"from":1,"steps":[
                {"type":"rename-table","from":"tasks","to":"checklist"},
                {"type":"rename-field","table":"checklist","from":"title","to":"label"},
                {"type":"add-field","table":"checklist","field":"required-note","value":"new"}
            ]}]
        })).unwrap();
        let next = old.migrate(&target).unwrap();
        assert!(next.matches_schema(&target));
        assert!(next.schema.migrations.is_empty());
        assert!(!next.tables.contains_key("tasks"));
        assert!(next.tables["settings"].is_empty());
        for prior in &old.tables["tasks"] {
            let row = next.tables["checklist"]
                .iter()
                .find(|row| row.id == prior.id)
                .unwrap();
            let mut expected = prior.values.clone();
            let title = expected.remove("title").unwrap();
            expected.insert("label".into(), title);
            expected.insert("required-note".into(), json!("new"));
            assert_eq!(row.values, expected);
        }
        assert!(next.migrate(&old.schema).is_err());
        let mut reordered = target.clone();
        reordered.tables.reverse();
        reordered.tables[1].fields.reverse();
        assert_eq!(next.migrate(&reordered).unwrap(), next);
        let mut changed = target.clone();
        changed.tables[0].fields[0].kind = PrivateFieldType::Text;
        assert!(
            next.migrate(&changed).is_err(),
            "same version cannot change type"
        );
        let mut changed = target.clone();
        changed.version = 3;
        changed.migrations.clear();
        changed.tables[0]
            .fields
            .retain(|field| field.name != "amount");
        assert!(
            next.migrate(&changed).is_err(),
            "even optional/absent field may not be removed"
        );
        let mut changed = target.clone();
        changed.version = 3;
        changed.migrations.clear();
        changed.tables.pop();
        assert!(
            next.migrate(&changed).is_err(),
            "empty table may not be removed"
        );
        let mut changed = target.clone();
        changed.migrations[0].steps.pop();
        assert!(
            old.migrate(&changed).is_err(),
            "added required field needs typed default"
        );
        let mut changed = target.clone();
        changed.migrations[0].steps[2] = PrivateMigrationStep::AddField {
            table: "checklist".into(),
            field: "required-note".into(),
            value: json!(null),
        };
        assert!(
            old.migrate(&changed).is_err(),
            "required default cannot be null"
        );
        let mut changed = target;
        changed.migrations[0].steps[1] = PrivateMigrationStep::RenameField {
            table: "checklist".into(),
            from: "absent".into(),
            to: "label".into(),
        };
        assert!(old.migrate(&changed).is_err());
        assert_eq!(old, db());
    }

    #[test]
    fn additive_schema_and_migration_only_definition_order_are_non_destructive() {
        let old = db();
        let mut target = old.schema.clone();
        target.version = 2;
        target.tables[0].fields.push(PrivateField {
            name: "note".into(),
            kind: PrivateFieldType::Text,
            optional: true,
        });
        let upgraded = old.migrate(&target).unwrap();
        assert_eq!(upgraded.tables, old.tables);
        target.migrations.push(PrivateMigration {
            from: 1,
            steps: vec![],
        });
        assert_eq!(upgraded.migrate(&target).unwrap(), upgraded);
    }
}
