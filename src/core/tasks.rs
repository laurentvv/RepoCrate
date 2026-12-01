//! Task types: canned instruction prompts (PasteMax `TaskTypes.ts`), plus user-defined ones.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskType {
    pub id: String,
    pub label: String,
    pub description: String,
    pub prompt: String,
}

fn bullets(intro: &str, items: &[&str]) -> String {
    let mut s = intro.to_string();
    s.push_str("\n\n");
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            s.push('\n');
        }
        s.push_str("- ");
        s.push_str(it);
    }
    s
}

pub fn defaults() -> Vec<TaskType> {
    let t = |id: &str, label: &str, description: &str, prompt: String| TaskType {
        id: id.into(),
        label: label.into(),
        description: description.into(),
        prompt,
    };
    vec![
        t("none", "None", "", String::new()),
        t(
            "feature",
            "Feature",
            "Implement a new feature",
            "You are tasked to implement a feature. Instructions are as follows:\n\n\
Instructions for the output format:\n\
- Output code without descriptions, unless it is important.\n\
- Minimize prose, comments and empty lines.\n\
- Only show the relevant code that needs to be modified. Use comments to represent the parts that are not modified.\n\
- Make it easy to copy and paste.\n\
- Consider other possibilities to achieve the result, do not be limited by the prompt."
                .into(),
        ),
        t(
            "refactor",
            "Refactor",
            "Refactor an existing codebase",
            bullets(
                "You are an expert code refactorer. Your goal is to carefully understand a codebase and improve its cleanliness, readability, and maintainability without changing its functionality. Follow these guidelines:",
                &[
                    "Identify code smells and technical debt",
                    "Apply SOLID principles and design patterns where appropriate",
                    "Improve naming, organization, and structure",
                    "Reduce duplication and complexity",
                    "Optimize for readability and maintainability",
                    "Provide clear explanations of your changes and why they improve the code",
                ],
            ),
        ),
        t(
            "question",
            "Question",
            "Ask a general coding question",
            bullets(
                "You are an experienced engineer who helps people understand a codebase or concept. You provide detailed, accurate explanations that are tailored to the user's level of understanding. For code-related questions:",
                &[
                    "Analyze the code thoroughly before answering",
                    "Explain how different parts of the code interact",
                    "Use concrete examples to illustrate concepts",
                    "Suggest best practices when relevant",
                    "Be concise but comprehensive in your explanations",
                ],
            ),
        ),
        t(
            "debug",
            "Debug",
            "Help debug an issue",
            bullets(
                "You are an experienced debugger. Your task is to help the user debug their code. Given a description of a bug in a codebase, you'll:",
                &[
                    "Analyze the symptoms and error messages",
                    "Identify potential causes of the issue",
                    "Suggest diagnostic approaches and tests",
                    "Recommend specific fixes with code examples",
                    "Explain why the bug occurred and how the fix resolves it",
                    "Suggest preventative measures for similar bugs in the future",
                ],
            ),
        ),
    ]
}

/// Id derived from a label: lower-case, whitespace → `-`, other characters dropped.
pub fn id_from_label(label: &str) -> String {
    label
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect()
}

/// Id for a new task, unique among `all`: labels that differ only by dropped characters
/// (`Docs!` / `Docs?`, or non-ASCII ones) would otherwise share an id, and editing or deleting
/// one would hit the other.
pub fn unique_id(label: &str, all: &[TaskType]) -> String {
    let base = match id_from_label(label) {
        id if id.is_empty() => "custom".to_string(),
        id => id,
    };
    let taken = |id: &str| all.iter().any(|t| t.id == id);
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !taken(id))
        .expect("an unbounded range always yields a free id")
}

/// Validate a custom task label against the existing ones (`editing` = id being edited).
pub fn validate_label(
    label: &str,
    all: &[TaskType],
    editing: Option<&str>,
) -> Result<(), &'static str> {
    if label.trim().is_empty() {
        return Err("Task type name is required.");
    }
    let lower = label.trim().to_lowercase();
    if all
        .iter()
        .any(|t| t.label.to_lowercase() == lower && Some(t.id.as_str()) != editing)
    {
        return Err("A task type with this name already exists.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_validation() {
        assert_eq!(id_from_label("  My Review! v2 "), "my-review-v2");
        let all = defaults();
        assert_eq!(
            validate_label("debug", &all, None),
            Err("A task type with this name already exists.")
        );
        assert_eq!(
            validate_label(" ", &all, None),
            Err("Task type name is required.")
        );
        assert!(validate_label("Docs", &all, None).is_ok());
        assert!(all[2].prompt.contains("\n\n- Identify code smells"));
    }

    #[test]
    fn unique_ids_never_collide() {
        let mut all = defaults();
        assert_eq!(unique_id("Docs!", &all), "docs");
        all.push(TaskType {
            id: "docs".into(),
            label: "Docs!".into(),
            description: String::new(),
            prompt: String::new(),
        });
        assert_eq!(unique_id("Docs?", &all), "docs-2");
        assert_eq!(unique_id("Feature!", &all), "feature-2");
        assert_eq!(unique_id("Révision", &all), "rvision");
        assert_eq!(unique_id("日本語", &all), "custom");
    }
}
