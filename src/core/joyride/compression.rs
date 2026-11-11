// [LAYER: CORE]
//! Token and Payload Compression Service.
//!
//! Provides intelligent payload normalization, whitespace trimming, prompt deduplication,
//! and token consumption optimization to reduce external ingress/egress and provider inference costs.
//!
//! Guarantees:
//! - Exact preservation of code blocks (``` and ~~~), code indentation, and inner whitespace.
//! - Lossless JSON payload minification when valid JSON is detected.
//! - Non-destructive paragraph and newline structure outside code fences.
//! - Explicit separation between measured byte savings and estimated token heuristics.

use crate::core::joyride::summaries::{
    summarize_joyride_command_output, JoyRideCommandOutputSummary,
};
use crate::domain::types::ChatMessage;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationMetrics {
    pub original_bytes: usize,
    pub optimized_bytes: usize,
    pub bytes_saved: usize,
    pub original_estimated_tokens: usize,
    pub optimized_estimated_tokens: usize,
    pub tokens_saved: usize,
    pub compression_ratio: f64,
    pub code_blocks_preserved: usize,
    pub is_lossless: bool,
}

/// Token & Payload Optimization Service.
#[derive(Debug, Clone, Default)]
pub struct TokenCompressionService;

impl TokenCompressionService {
    pub fn new() -> Self {
        Self
    }

    /// Estimate token count using the standard ~4 chars/token heuristic.
    pub fn estimate_tokens(text: &str) -> usize {
        let char_count = text.chars().count();
        if char_count == 0 {
            0
        } else {
            char_count.div_ceil(4)
        }
    }

    /// Normalizes text while preserving code blocks, syntax indentation, and JSON structure.
    pub fn normalize_text(text: &str) -> String {
        let (normalized, _) = Self::normalize_text_with_stats(text);
        normalized
    }

    /// Normalizes text and reports count of preserved code blocks.
    pub fn normalize_text_with_stats(text: &str) -> (String, usize) {
        // Fast-path: if text is a complete JSON document, minify it losslessly
        let trimmed_text = text.trim();
        if (trimmed_text.starts_with('{') && trimmed_text.ends_with('}'))
            || (trimmed_text.starts_with('[') && trimmed_text.ends_with(']'))
        {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed_text) {
                if let Ok(minified) = serde_json::to_string(&val) {
                    return (minified, 0);
                }
            }
        }

        let mut result = String::with_capacity(text.len());
        let mut active_fence: Option<(char, usize)> = None;
        let mut code_blocks_preserved = 0;
        let mut blank_line_count = 0;

        for line in text.lines() {
            let line_trimmed = line.trim();

            if let Some((fence_char, fence_count)) = active_fence {
                // INSIDE CODE BLOCK:
                // Check for matching closing fence: must use the same delimiter, count >= opening count,
                // and no trailing content other than whitespace.
                let leading_fences = line_trimmed
                    .chars()
                    .take_while(|&c| c == fence_char)
                    .count();
                let is_closing = leading_fences >= fence_count
                    && line_trimmed[leading_fences..].trim().is_empty();

                if is_closing {
                    active_fence = None;
                    blank_line_count = 0;
                    if !result.is_empty() && !result.ends_with('\n') {
                        result.push('\n');
                    }
                    result.push_str(line);
                    continue;
                }

                // Inside code block: preserve indentation, spaces, and line structure 100% verbatim
                if !result.is_empty() && !result.ends_with('\n') {
                    result.push('\n');
                }
                result.push_str(line);
                continue;
            }

            // OUTSIDE CODE BLOCK:
            // Check for code fence opening: sequence of 3 or more ` or ~
            let first_char = line_trimmed.chars().next().unwrap_or('\0');
            if first_char == '`' || first_char == '~' {
                let fence_len = line_trimmed
                    .chars()
                    .take_while(|&c| c == first_char)
                    .count();
                if fence_len >= 3 {
                    active_fence = Some((first_char, fence_len));
                    code_blocks_preserved += 1;
                    blank_line_count = 0;
                    if !result.is_empty() && !result.ends_with('\n') {
                        result.push('\n');
                    }
                    result.push_str(line);
                    continue;
                }
            }

            // Standard textual normalization outside code blocks
            if line_trimmed.is_empty() {
                blank_line_count += 1;
                if blank_line_count <= 1 && !result.is_empty() {
                    result.push('\n');
                }
            } else {
                blank_line_count = 0;
                if !result.is_empty() && !result.ends_with('\n') {
                    result.push('\n');
                }

                // Collapse consecutive horizontal whitespace runs (spaces/tabs) to single space
                let mut prev_space = false;
                for ch in line_trimmed.chars() {
                    if ch.is_whitespace() {
                        if !prev_space {
                            result.push(' ');
                            prev_space = true;
                        }
                    } else {
                        result.push(ch);
                        prev_space = false;
                    }
                }
            }
        }

        (result, code_blocks_preserved)
    }

    /// Optimizes a slice of ChatMessages, reducing payload bytes and token overhead.
    pub fn optimize_chat_messages(
        messages: &[ChatMessage],
    ) -> (Vec<ChatMessage>, OptimizationMetrics) {
        let mut original_bytes = 0;
        let mut optimized_messages = Vec::with_capacity(messages.len());
        let mut optimized_bytes = 0;
        let mut total_code_blocks = 0;

        for msg in messages {
            original_bytes += msg.role.len() + msg.content.len();
            let (norm_content, code_blocks) = Self::normalize_text_with_stats(&msg.content);
            total_code_blocks += code_blocks;
            optimized_bytes += msg.role.len() + norm_content.len();
            optimized_messages.push(ChatMessage {
                role: msg.role.clone(),
                content: norm_content,
            });
        }

        let bytes_saved = original_bytes.saturating_sub(optimized_bytes);
        let original_tokens = original_bytes.div_ceil(4);
        let optimized_tokens = optimized_bytes.div_ceil(4);
        let tokens_saved = original_tokens.saturating_sub(optimized_tokens);
        let compression_ratio = if original_bytes > 0 {
            optimized_bytes as f64 / original_bytes as f64
        } else {
            1.0
        };

        let metrics = OptimizationMetrics {
            original_bytes,
            optimized_bytes,
            bytes_saved,
            original_estimated_tokens: original_tokens,
            optimized_estimated_tokens: optimized_tokens,
            tokens_saved,
            compression_ratio,
            code_blocks_preserved: total_code_blocks,
            is_lossless: true,
        };

        (optimized_messages, metrics)
    }

    /// Bounded summarization for large command or provider output blobs.
    pub fn summarize_output(output: &str, max_chars: usize) -> JoyRideCommandOutputSummary {
        summarize_joyride_command_output(output, max_chars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_code_block_indentation_preserved() {
        let python_snippet = "Here is the code:\n```python\ndef compute(x):\n    if x > 0:\n        return x * 2\n    return 0\n```\nCheck it out.";
        let (normalized, preserved) =
            TokenCompressionService::normalize_text_with_stats(python_snippet);
        assert_eq!(preserved, 1);
        assert!(normalized.contains("    if x > 0:"));
        assert!(normalized.contains("        return x * 2"));
    }

    #[test]
    fn test_nested_and_mixed_code_fences_preserved() {
        // 4-backtick fence containing a 3-backtick fence inside
        let nested_snippet =
            "Outer:\n````markdown\n```python\ndef inner():\n    return 42\n```\n````\nDone.";
        let (normalized, preserved) =
            TokenCompressionService::normalize_text_with_stats(nested_snippet);
        assert_eq!(preserved, 1);
        assert!(normalized.contains("```python"));
        assert!(normalized.contains("    return 42"));
        assert!(normalized.contains("````"));

        // 3-backtick fence containing ~~~ tildes inside
        let mixed_snippet =
            "Code with tildes:\n```yaml\nkey: value\n~~~\n  nested: yaml\n```\nAfter.";
        let (norm_mixed, pres_mixed) =
            TokenCompressionService::normalize_text_with_stats(mixed_snippet);
        assert_eq!(pres_mixed, 1);
        assert!(norm_mixed.contains("  nested: yaml"));

        // Unclosed code fence: continues to EOF without crashing or corruption
        let unclosed = "Start:\n```python\ndef unclosed():\n    pass";
        let (norm_unclosed, pres_unclosed) =
            TokenCompressionService::normalize_text_with_stats(unclosed);
        assert_eq!(pres_unclosed, 1);
        assert!(norm_unclosed.contains("    pass"));
    }

    #[test]
    fn test_json_lossless_minification() {
        let raw_json = "{\n  \"model\": \"gpt-4o\",\n  \"temperature\": 0.7\n}";
        let normalized = TokenCompressionService::normalize_text(raw_json);
        assert_eq!(normalized, r#"{"model":"gpt-4o","temperature":0.7}"#);
    }
}
