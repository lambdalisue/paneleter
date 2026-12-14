use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, Value};

pub use paneleter_core::Selection;

/// A TOML file edited in place: values are changed one at a time, and
/// everything else in the file, comments included, is kept as written.
#[derive(Debug, Clone)]
pub struct TomlFile {
    document: DocumentMut,
}

impl TomlFile {
    pub fn parse(text: impl AsRef<str>) -> Result<Self, String> {
        text.as_ref()
            .parse()
            .map(|document| Self { document })
            .map_err(|error: toml_edit::TomlError| error.to_string())
    }

    pub fn text(&self) -> String {
        self.document.to_string()
    }

    fn item(&self, path: &[&str]) -> Option<&Item> {
        let (last, tables) = path.split_last()?;
        let mut table = self.document.as_table() as &dyn toml_edit::TableLike;
        for key in tables {
            table = table.get(key)?.as_table_like()?;
        }
        table.get(last)
    }

    pub fn bool(&self, path: &[&str]) -> Option<bool> {
        self.item(path)?.as_bool()
    }

    pub fn integer(&self, path: &[&str]) -> Option<i64> {
        self.item(path)?.as_integer()
    }

    pub fn float(&self, path: &[&str]) -> Option<f64> {
        let item = self.item(path)?;
        item.as_float()
            .or_else(|| item.as_integer().map(|value| value as f64))
    }

    pub fn string(&self, path: &[&str]) -> Option<String> {
        self.item(path)?.as_str().map(Into::into)
    }

    pub fn strings(&self, path: &[&str]) -> Option<Vec<String>> {
        let array = self.item(path)?.as_array()?;
        Some(
            array
                .iter()
                .filter_map(|value| value.as_str().map(Into::into))
                .collect(),
        )
    }

    pub fn numbers(&self, path: &[&str]) -> Option<Vec<f64>> {
        let array = self.item(path)?.as_array()?;
        Some(array.iter().filter_map(number).collect())
    }

    /// The keys of the table at `path`, in the order written.
    pub fn keys(&self, path: &[&str]) -> Vec<String> {
        self.item(path)
            .and_then(Item::as_table_like)
            .map(|table| table.iter().map(|(key, _)| key.to_owned()).collect())
            .unwrap_or_default()
    }

    pub fn set_numbers(&mut self, path: &[&str], values: &[f64]) {
        let array: Array = values.iter().map(|value| float_value(*value)).collect();
        self.set(path, Value::Array(array));
    }

    /// Sets the value at `path`, creating the tables on the way. A value
    /// already there keeps its comments.
    pub fn set(&mut self, path: &[&str], value: impl Into<Value>) {
        let Some((last, tables)) = path.split_last() else {
            return;
        };
        let mut table = self.document.as_table_mut() as &mut dyn toml_edit::TableLike;
        for key in tables {
            if table.get(key).and_then(Item::as_table_like).is_none() {
                table.insert(key, Item::Table(Table::new()));
            }
            table = table
                .get_mut(key)
                .and_then(Item::as_table_like_mut)
                .expect("inserted above");
        }
        let mut value = value.into();
        match table.get_mut(last) {
            Some(Item::Value(old)) => {
                *value.decor_mut() = old.decor().clone();
                *old = value;
            }
            _ => {
                table.insert(last, Item::Value(value));
            }
        }
    }

    pub fn remove(&mut self, path: &[&str]) {
        let Some((last, tables)) = path.split_last() else {
            return;
        };
        let mut table = self.document.as_table_mut() as &mut dyn toml_edit::TableLike;
        for key in tables {
            let Some(next) = table.get_mut(key).and_then(Item::as_table_like_mut) else {
                return;
            };
            table = next;
        }
        table.remove(last);
    }

    /// The hotkey bindings, in the order of their keys.
    pub fn bindings(&self) -> Vec<Binding> {
        let Some(table) = self.item(&["bindings"]).and_then(Item::as_table_like) else {
            return Vec::new();
        };
        let mut bindings: Vec<_> = table
            .iter()
            .filter_map(|(key, item)| Some(Binding::new(key, item.as_str()?)))
            .collect();
        bindings.sort();
        bindings
    }

    /// Binds `command` to `hotkey` alone, or unbinds it with `None`. A hotkey
    /// another command held is taken from it.
    pub fn bind(&mut self, command: &str, hotkey: Option<&str>) {
        if self
            .item(&["bindings"])
            .and_then(Item::as_table_like)
            .is_none()
        {
            self.document.insert("bindings", Item::Table(Table::new()));
        }
        let table = self.document["bindings"]
            .as_table_like_mut()
            .expect("inserted above");
        let stale: Vec<String> = table
            .iter()
            .filter(|(key, item)| item.as_str() == Some(command) || Some(*key) == hotkey)
            .map(|(key, _)| key.to_owned())
            .collect();
        // A comment above a binding belongs to the command it describes, so it
        // moves to the command's new key.
        let comment = stale
            .iter()
            .find(|key| table.get(key).and_then(Item::as_str) == Some(command))
            .and_then(|key| table.key(key))
            .and_then(|key| key.leaf_decor().prefix().cloned());
        for key in stale {
            table.remove(&key);
        }
        if let Some(hotkey) = hotkey {
            table.insert(hotkey, Item::Value(command.into()));
            if let (Some(comment), Some(mut key)) = (comment, table.key_mut(hotkey)) {
                key.leaf_decor_mut().set_prefix(comment);
            }
        }
    }

    pub fn display_rules(&self) -> Vec<DisplayRule> {
        self.rule_tables("display_rules")
            .map(|table| DisplayRule {
                name: text(table, "name"),
                selection: selection(table),
                conditions: conditions(table),
                layouts: table
                    .get("layouts")
                    .and_then(Item::as_array)
                    .map(|array| {
                        array
                            .iter()
                            .filter_map(|v| v.as_str().map(Into::into))
                            .collect()
                    })
                    .unwrap_or_default(),
                layout: table.get("layout").and_then(Item::as_str).map(Into::into),
            })
            .collect()
    }

    pub fn window_rules(&self) -> Vec<WindowRule> {
        self.rule_tables("window_rules")
            .map(|table| WindowRule {
                name: text(table, "name"),
                selection: selection(table),
                conditions: conditions(table),
                display: text(table, "display"),
                panel: table
                    .get("panel")
                    .and_then(Item::as_integer)
                    .unwrap_or(1)
                    .try_into()
                    .unwrap_or(1),
            })
            .collect()
    }

    fn rule_tables(&self, kind: &str) -> impl Iterator<Item = &Table> {
        self.document
            .get(kind)
            .and_then(Item::as_array_of_tables)
            .into_iter()
            .flat_map(ArrayOfTables::iter)
    }

    fn rule_tables_mut(&mut self, kind: &str) -> &mut ArrayOfTables {
        if self
            .document
            .get(kind)
            .and_then(Item::as_array_of_tables)
            .is_none()
        {
            self.document
                .insert(kind, Item::ArrayOfTables(ArrayOfTables::new()));
        }
        self.document[kind]
            .as_array_of_tables_mut()
            .expect("inserted above")
    }

    /// Writes `rule` over the display rule at `index`, changing only the
    /// keys whose values differ.
    pub fn set_display_rule(&mut self, index: usize, rule: &DisplayRule) {
        let Some(table) = self.rule_tables_mut("display_rules").get_mut(index) else {
            return;
        };
        write_rule_head(table, &rule.name, rule.selection, &rule.conditions);
        let layouts: Vec<&str> = rule.layouts.iter().map(String::as_str).collect();
        let current: Option<Vec<&str>> = table
            .get("layouts")
            .and_then(Item::as_array)
            .map(|array| array.iter().filter_map(Value::as_str).collect());
        match (layouts.is_empty(), current) {
            (true, _) => {
                table.remove("layouts");
            }
            (false, Some(current)) if current == layouts => {}
            (false, _) => {
                table.insert(
                    "layouts",
                    Item::Value(Value::Array(layouts.into_iter().collect())),
                );
            }
        }
        write_optional(table, "layout", rule.layout.as_deref().map(Value::from));
    }

    pub fn add_display_rule(&mut self, rule: &DisplayRule) {
        self.rule_tables_mut("display_rules").push(Table::new());
        let index = self.rule_tables_mut("display_rules").len() - 1;
        self.set_display_rule(index, rule);
    }

    pub fn remove_display_rule(&mut self, index: usize) {
        self.rule_tables_mut("display_rules").remove(index);
    }

    pub fn move_display_rule(&mut self, from: usize, to: usize) {
        move_table(self.rule_tables_mut("display_rules"), from, to);
    }

    /// Writes `rule` over the window rule at `index`, changing only the keys
    /// whose values differ.
    pub fn set_window_rule(&mut self, index: usize, rule: &WindowRule) {
        let Some(table) = self.rule_tables_mut("window_rules").get_mut(index) else {
            return;
        };
        write_rule_head(table, &rule.name, rule.selection, &rule.conditions);
        if table.get("display").and_then(Item::as_str) != Some(&rule.display) {
            table.insert("display", Item::Value(rule.display.as_str().into()));
        }
        let panel = i64::try_from(rule.panel).unwrap_or(1);
        if table.get("panel").and_then(Item::as_integer) != Some(panel) {
            table.insert("panel", Item::Value(panel.into()));
        }
    }

    pub fn add_window_rule(&mut self, rule: &WindowRule) {
        self.rule_tables_mut("window_rules").push(Table::new());
        let index = self.rule_tables_mut("window_rules").len() - 1;
        self.set_window_rule(index, rule);
    }

    pub fn remove_window_rule(&mut self, index: usize) {
        self.rule_tables_mut("window_rules").remove(index);
    }

    pub fn move_window_rule(&mut self, from: usize, to: usize) {
        move_table(self.rule_tables_mut("window_rules"), from, to);
    }
}

/// A hotkey and the command it runs, as written in the hotkey file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Binding {
    pub hotkey: String,
    pub command: String,
}

impl Binding {
    pub fn new(hotkey: impl Into<String>, command: impl Into<String>) -> Self {
        Self {
            hotkey: hotkey.into(),
            command: command.into(),
        }
    }
}

/// A display rule as the settings window shows and edits it.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayRule {
    pub name: String,
    pub selection: Selection,
    pub conditions: Vec<Condition>,
    pub layouts: Vec<String>,
    pub layout: Option<String>,
}

/// A window rule as the settings window shows and edits it.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowRule {
    pub name: String,
    pub selection: Selection,
    pub conditions: Vec<Condition>,
    pub display: String,
    pub panel: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    pub field: String,
    pub comparison: Comparison,
}

impl Condition {
    pub fn new(field: impl Into<String>, comparison: Comparison) -> Self {
        Self {
            field: field.into(),
            comparison,
        }
    }

    /// Whether a display or window with `attributes` meets the condition; an
    /// invalid pattern meets nothing.
    pub fn matches(&self, attributes: &paneleter_core::Attributes) -> bool {
        use paneleter_core::{AttributeValue, Comparison as Rule};
        let comparison = match &self.comparison {
            Comparison::Equals(Scalar::Text(text)) => {
                Rule::Equals(AttributeValue::String(text.clone()))
            }
            Comparison::Equals(Scalar::Number(value)) => {
                Rule::Equals(AttributeValue::Number(*value))
            }
            Comparison::Equals(Scalar::Bool(flag)) => Rule::Equals(AttributeValue::Bool(*flag)),
            Comparison::Regex(pattern) => match regex::Regex::new(pattern) {
                Ok(pattern) => Rule::Regex(pattern),
                Err(_) => return false,
            },
            Comparison::AtLeast(min) => Rule::AtLeast(*min),
            Comparison::Range(min, max) => Rule::Range(*min, *max),
            Comparison::Near(center, tolerance) => Rule::Near(*center, *tolerance),
        };
        paneleter_core::Condition {
            field: self.field.clone(),
            comparison,
        }
        .matches(attributes)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Comparison {
    Equals(Scalar),
    Regex(String),
    AtLeast(f64),
    Range(f64, f64),
    Near(f64, f64),
}

/// A value an attribute is compared with for equality.
#[derive(Debug, Clone, PartialEq)]
pub enum Scalar {
    Text(String),
    Number(f64),
    Bool(bool),
}

impl From<&str> for Scalar {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}

fn text(table: &Table, key: &str) -> String {
    table
        .get(key)
        .and_then(Item::as_str)
        .unwrap_or_default()
        .into()
}

fn selection(table: &Table) -> Selection {
    match table.get("selection").and_then(Item::as_str) {
        Some("unique") => Selection::Unique,
        _ => Selection::All,
    }
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_float()
        .or_else(|| value.as_integer().map(|value| value as f64))
}

fn conditions(table: &Table) -> Vec<Condition> {
    let Some(array) = table.get("match").and_then(Item::as_array) else {
        return Vec::new();
    };
    array
        .iter()
        .filter_map(Value::as_inline_table)
        .filter_map(|condition| {
            let field = condition.get("field")?.as_str()?;
            let comparison = if let Some(value) = condition.get("equals") {
                Comparison::Equals(match value {
                    Value::String(text) => Scalar::Text(text.value().clone()),
                    Value::Boolean(flag) => Scalar::Bool(*flag.value()),
                    other => Scalar::Number(number(other)?),
                })
            } else if let Some(pattern) = condition.get("regex") {
                Comparison::Regex(pattern.as_str()?.into())
            } else if let Some(min) = condition.get("at_least") {
                Comparison::AtLeast(number(min)?)
            } else if let Some(range) = condition.get("range").and_then(Value::as_array) {
                Comparison::Range(number(range.get(0)?)?, number(range.get(1)?)?)
            } else {
                Comparison::Near(
                    number(condition.get("near")?)?,
                    number(condition.get("tolerance")?)?,
                )
            };
            Some(Condition::new(field, comparison))
        })
        .collect()
}

fn float_value(value: f64) -> Value {
    if value.fract() == 0. && value.abs() < 1e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

fn condition_value(condition: &Condition) -> Value {
    let mut table = InlineTable::new();
    table.insert("field", condition.field.as_str().into());
    match &condition.comparison {
        Comparison::Equals(Scalar::Text(text)) => {
            table.insert("equals", text.as_str().into());
        }
        Comparison::Equals(Scalar::Number(value)) => {
            table.insert("equals", float_value(*value));
        }
        Comparison::Equals(Scalar::Bool(flag)) => {
            table.insert("equals", (*flag).into());
        }
        Comparison::Regex(pattern) => {
            table.insert("regex", pattern.as_str().into());
        }
        Comparison::AtLeast(min) => {
            table.insert("at_least", float_value(*min));
        }
        Comparison::Range(min, max) => {
            table.insert(
                "range",
                Value::Array([float_value(*min), float_value(*max)].into_iter().collect()),
            );
        }
        Comparison::Near(center, tolerance) => {
            table.insert("near", float_value(*center));
            table.insert("tolerance", float_value(*tolerance));
        }
    }
    Value::InlineTable(table)
}

fn write_rule_head(table: &mut Table, name: &str, selection: Selection, conditions: &[Condition]) {
    if table.get("name").and_then(Item::as_str) != Some(name) {
        table.insert("name", Item::Value(name.into()));
    }
    let written = match table.get("selection").and_then(Item::as_str) {
        Some("unique") => Selection::Unique,
        _ => Selection::All,
    };
    if written != selection {
        write_optional(
            table,
            "selection",
            (selection == Selection::Unique).then(|| Value::from("unique")),
        );
    }
    let current = self::conditions(table);
    if current != conditions {
        let mut array: Array = conditions.iter().map(condition_value).collect();
        for value in array.iter_mut() {
            value.decor_mut().set_prefix("\n  ");
        }
        array.set_trailing_comma(true);
        array.set_trailing("\n");
        table.insert("match", Item::Value(Value::Array(array)));
    }
}

fn write_optional(table: &mut Table, key: &str, value: Option<Value>) {
    match value {
        None => {
            table.remove(key);
        }
        Some(value) => {
            let same = table
                .get(key)
                .and_then(Item::as_value)
                .is_some_and(|old| old.to_string().trim() == value.to_string().trim());
            if !same {
                table.insert(key, Item::Value(value));
            }
        }
    }
}

fn move_table(tables: &mut ArrayOfTables, from: usize, to: usize) {
    if from >= tables.len() || to >= tables.len() || from == to {
        return;
    }
    let mut all: Vec<Table> = tables.iter().cloned().collect();
    let moved = all.remove(from);
    all.insert(to, moved);
    tables.clear();
    for table in all {
        tables.push(table);
    }
}
