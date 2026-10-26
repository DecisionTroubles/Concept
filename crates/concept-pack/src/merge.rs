use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Conflict {
    pub path: String,
    pub base: Value,
    pub local: Value,
    pub incoming: Value,
    pub local_missing: bool,
    pub incoming_missing: bool,
}
pub struct MergePreview {
    pub value: Value,
    pub conflicts: Vec<Conflict>,
}

/// Merge disjoint object changes. Arrays are atomic to avoid silently changing order.
pub fn preview(base: &Value, local: &Value, incoming: &Value) -> MergePreview {
    fn merge(
        path: &str,
        base: Option<&Value>,
        local: Option<&Value>,
        incoming: Option<&Value>,
        conflicts: &mut Vec<Conflict>,
    ) -> Option<Value> {
        if local == incoming || incoming == base {
            return local.cloned();
        }
        if local == base {
            return incoming.cloned();
        }
        if let (Some(Value::Object(b)), Some(Value::Object(l)), Some(Value::Object(r))) =
            (base, local, incoming)
        {
            let keys: std::collections::BTreeSet<_> =
                b.keys().chain(l.keys()).chain(r.keys()).collect();
            let mut result = serde_json::Map::new();
            for key in keys {
                if let Some(value) = merge(
                    &format!("{}/{}", path, key.replace('~', "~0").replace('/', "~1")),
                    b.get(key),
                    l.get(key),
                    r.get(key),
                    conflicts,
                ) {
                    result.insert(key.clone(), value);
                }
            }
            return Some(Value::Object(result));
        }
        conflicts.push(Conflict {
            path: path.into(),
            base: base.cloned().unwrap_or(Value::Null),
            local: local.cloned().unwrap_or(Value::Null),
            incoming: incoming.cloned().unwrap_or(Value::Null),
            local_missing: local.is_none(),
            incoming_missing: incoming.is_none(),
        });
        local.cloned()
    }
    let mut conflicts = Vec::new();
    let result =
        merge("", Some(base), Some(local), Some(incoming), &mut conflicts).unwrap_or(Value::Null);
    MergePreview {
        value: result,
        conflicts,
    }
}
pub fn three_way(base: &Value, local: &Value, incoming: &Value) -> Result<Value, Vec<Conflict>> {
    let result = preview(base, local, incoming);
    if result.conflicts.is_empty() {
        Ok(result.value)
    } else {
        Err(result.conflicts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn merges_disjoint_changes() {
        assert_eq!(
            three_way(
                &json!({"a":1,"b":1}),
                &json!({"a":2,"b":1}),
                &json!({"a":1,"b":2})
            )
            .unwrap(),
            json!({"a":2,"b":2})
        );
    }
    #[test]
    fn deletion_conflicts_with_edit_and_order_is_not_guessed() {
        assert!(three_way(&json!({"a":1}), &json!({}), &json!({"a":2})).is_err());
        assert!(three_way(&json!([1, 2]), &json!([2, 1]), &json!([1, 2, 3])).is_err());
    }
}
