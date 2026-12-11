//! Popup Actions: a name and the instruction sent to the LLM. The editor and
//! icons arrive with ticket 07; these shipped defaults are hardcoded for now.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub name: String,
    pub instruction: String,
}

impl Action {
    /// The instruction followed by the selected text, one blank line apart.
    pub fn prompt(&self, text: &str) -> String {
        format!("{}\n\n{}", self.instruction.trim(), text.trim())
    }
}

/// The Actions the Popup ships with until ticket 07 makes them editable.
pub fn shipped_actions() -> Vec<Action> {
    vec![
        Action {
            name: "Summarize".to_string(),
            instruction: "Summarize the following text in at most three sentences. Reply with the summary only."
                .to_string(),
        },
        Action {
            name: "Translate".to_string(),
            instruction: "Translate the following text into English. Reply with the translation only."
                .to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::shipped_actions;

    #[test]
    fn the_shipped_actions_are_summarize_and_translate() {
        let actions = shipped_actions();

        let names: Vec<&str> = actions.iter().map(|action| action.name.as_str()).collect();
        assert_eq!(names, ["Summarize", "Translate"]);
        assert!(actions
            .iter()
            .all(|action| !action.instruction.trim().is_empty()));
    }

    #[test]
    fn an_action_prompt_carries_its_instruction_and_the_selected_text() {
        let summarize = &shipped_actions()[0];

        let prompt = summarize.prompt("  A long selected paragraph.  ");

        assert!(prompt.starts_with(&summarize.instruction), "{prompt}");
        assert!(prompt.contains("A long selected paragraph."), "{prompt}");
        assert!(!prompt.contains("  A long"), "the text is trimmed");
    }
}
