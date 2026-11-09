// [LAYER: CORE]
//! Bounded summaries for JoyRide execution artifacts to prevent large terminal/output blobs
//! from exhausting hot execution memory.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoyRideCommandOutputSummary {
    pub text: String,
    pub original_bytes: usize,
    pub summary_bytes: usize,
    pub truncated: bool,
}

pub fn summarize_joyride_command_output(
    output: &str,
    max_chars: usize,
) -> JoyRideCommandOutputSummary {
    let original_bytes = output.len();
    let char_count = output.chars().count();
    if char_count <= max_chars {
        return JoyRideCommandOutputSummary {
            text: output.to_string(),
            original_bytes,
            summary_bytes: original_bytes,
            truncated: false,
        };
    }

    let head_len = (max_chars * 65) / 100;
    let tail_len = max_chars.saturating_sub(head_len);
    let head: String = output.chars().take(head_len).collect();
    let tail: String = output
        .chars()
        .rev()
        .take(tail_len)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    let text = format!(
        "{head}\n\n[JoyRide summary truncated {} chars]\n\n{tail}",
        char_count.saturating_sub(max_chars)
    );
    let summary_bytes = text.len();

    JoyRideCommandOutputSummary {
        text,
        original_bytes,
        summary_bytes,
        truncated: true,
    }
}

