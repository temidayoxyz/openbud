//! OpenCode question requests share the durable human-input queue with
//! permissions. Answers are ordered by field and never grant a permission.
use crate::{
    models::{ApprovalRequest, ServerEvent},
    OpenBudEngine,
};
use anyhow::{anyhow, ensure, Result};
use serde::Deserialize;
use serde_json::Value;

// OpenCode 2 question tools emit keyed forms. Only adapt fields we can
// represent faithfully. Other forms must never become permission prompts.
pub(crate) fn form_questions(form: &Value) -> Result<Value> {
    ensure!(
        form["metadata"]["kind"] == "question",
        "Unsupported OpenCode form"
    );
    let fields = form["fields"]
        .as_array()
        .ok_or_else(|| anyhow!("Missing form fields"))?;
    let mut keys = std::collections::HashSet::new();
    let mut questions = Vec::new();
    for field in fields {
        let key = field["key"]
            .as_str()
            .ok_or_else(|| anyhow!("Missing field key"))?;
        ensure!(
            keys.insert(key)
                && field.get("when").is_none()
                && matches!(field["type"].as_str(), Some("string" | "multiselect")),
            "Unsupported OpenCode question field"
        );
        let options = field
            .get("options")
            .cloned()
            .unwrap_or_else(|| serde_json::json!([]));
        questions.push(serde_json::json!({
            "question":field.get("description").unwrap_or(&field["title"]),
            "header":field["title"],
            "multiple":field["type"] == "multiselect",
            "custom":field["custom"].as_bool().unwrap_or(options == serde_json::json!([])),
            "options":options
        }));
    }
    Ok(Value::Array(questions))
}

pub(crate) fn form_answer(form: &Value, answers: &Value) -> Result<Value> {
    let mut answer = serde_json::Map::new();
    for (i, field) in form["fields"]
        .as_array()
        .ok_or_else(|| anyhow!("Missing form fields"))?
        .iter()
        .enumerate()
    {
        let values = answers[i]
            .as_array()
            .ok_or_else(|| anyhow!("Missing form answer"))?;
        let mapped: Vec<Value> = values
            .iter()
            .map(|v| {
                field["options"]
                    .as_array()
                    .and_then(|options| options.iter().find(|o| o["label"] == *v))
                    .and_then(|o| o.get("value"))
                    .unwrap_or(v)
                    .clone()
            })
            .collect();
        let value = if field["type"] == "multiselect" {
            Value::Array(mapped)
        } else {
            mapped
                .into_iter()
                .next()
                .ok_or_else(|| anyhow!("Missing single answer"))?
        };
        answer.insert(
            field["key"]
                .as_str()
                .ok_or_else(|| anyhow!("Missing field key"))?
                .to_owned(),
            value,
        );
    }
    Ok(Value::Object(answer))
}

#[derive(Deserialize)]
struct Choice {
    label: String,
    #[serde(default, rename = "description")]
    _description: String,
}

#[derive(Deserialize)]
struct Field {
    question: String,
    options: Vec<Choice>,
    #[serde(default)]
    multiple: bool,
    custom: Option<bool>,
}

fn fields(value: &Value) -> Result<Vec<Field>> {
    let fields: Vec<Field> = serde_json::from_value(value.clone())?;
    ensure!(!fields.is_empty(), "Empty question request");
    for field in &fields {
        ensure!(
            !field.question.trim().is_empty()
                && (!field.options.is_empty() || field.custom != Some(false)),
            "Invalid question"
        );
    }
    Ok(fields)
}

pub(crate) fn description(questions: &Value) -> Result<String> {
    Ok(fields(questions)?
        .into_iter()
        .map(|q| q.question)
        .collect::<Vec<_>>()
        .join("\n"))
}

fn validate(questions: &Value, answers: &[Vec<String>]) -> Result<()> {
    let fields = fields(questions)?;
    ensure!(fields.len() == answers.len(), "Answer each question");
    for (field, choices) in fields.iter().zip(answers) {
        ensure!(
            !choices.is_empty() && (field.multiple || choices.len() == 1),
            "Invalid number of choices"
        );
        let mut seen = std::collections::HashSet::new();
        for text in choices {
            ensure!(
                !text.trim().is_empty() && seen.insert(text),
                "Empty or duplicate choice"
            );
            ensure!(
                field.custom != Some(false) || field.options.iter().any(|o| &o.label == text),
                "Select a listed option"
            );
        }
    }
    Ok(())
}

impl OpenBudEngine {
    pub fn answer_question(
        &self,
        id: &str,
        answers: Option<Vec<Vec<String>>>,
    ) -> Result<ApprovalRequest> {
        let request = self
            .db
            .get_approval(id)?
            .ok_or_else(|| anyhow!("Unknown question"))?;
        ensure!(request.action_kind == "question", "Expected a question");
        let status = if let Some(values) = &answers {
            validate(&request.payload["questions"], values)?;
            "answered"
        } else {
            "dismissed"
        };
        let updated = self
            .db
            .resolve_input(id, status, answers.as_deref())?
            .ok_or_else(|| anyhow!("Question is no longer pending"))?;
        let _ = self
            .events
            .send(ServerEvent::ApprovalUpdated(updated.clone()));
        Ok(updated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn form_preserves_keys_types_and_option_values() {
        let mut form = json!({"metadata":{"kind":"question"}, "fields":[
            {"type":"string","key":"time","description":"When?", "custom":true},
            {"type":"multiselect","key":"days","title":"Days?", "options":[
                {"label":"Monday","value":"mon"}, {"label":"Friday","value":"fri"}
            ]}
        ]});
        let q = form_questions(&form).unwrap();
        assert_eq!(description(&q).unwrap(), "When?\nDays?");
        let answers = json!([["Noon"], ["Monday", "Friday"]]);
        validate(
            &q,
            &serde_json::from_value::<Vec<Vec<String>>>(answers.clone()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            form_answer(&form, &answers).unwrap(),
            json!({"time":"Noon","days":["mon","fri"]})
        );
        form["fields"][1]["type"] = json!("external");
        assert!(form_questions(&form).is_err());
    }

    #[test]
    fn enforce_order_cardinality_and_custom_choices() {
        let q = json!([{"question":"Time?", "options":[]},
        {"question":"Days?", "options":[{"label":"Mon"},{"label":"Fri"}],"multiple":true,"custom":false}]);
        let input = |times: &[&str], days: &[&str]| {
            validate(
                &q,
                &[
                    times.iter().map(|s| s.to_string()).collect(),
                    days.iter().map(|s| s.to_string()).collect(),
                ],
            )
        };
        assert!(input(&["noon"], &["Mon", "Fri"]).is_ok());
        assert!(input(&["noon"], &["Sat"]).is_err());
        assert!(input(&["noon", "8"], &["Mon"]).is_err());
        assert!(input(&[" "], &["Mon"]).is_err());
        assert!(input(&["noon"], &["Mon", "Mon"]).is_err());
        assert!(validate(&q, &[]).is_err());
    }
}
