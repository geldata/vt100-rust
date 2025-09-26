//! Command history tracking via OSC 133 shell integration.
//!
//! This module provides types and functionality for tracking shell commands
//! executed in a terminal, including timing information, exit codes, and
//! screen positions for input and output extraction.

use crate::grid::AbsolutePos;

/// Represents a single command in the command history
#[derive(Debug, Clone)]
pub struct CommandHistory {
    /// Sequential command number (starts from 1)
    pub command_number: u64,
    /// The command text (between prompt end and command start)
    pub command: String,
    /// Exit code if available
    pub exit_code: Option<i32>,
    /// Timestamp when command input started
    pub start_time: Option<std::time::SystemTime>,
    /// Timestamp when command execution ended
    pub end_time: Option<std::time::SystemTime>,
    /// Absolute cursor position where command execution started
    pub(crate) output_start_pos: Option<AbsolutePos>,
    /// Absolute cursor position in scrollback where command execution ended
    pub(crate) output_end_pos: Option<AbsolutePos>,
}

impl CommandHistory {
    /// Calculate the duration between command start and end
    #[must_use]
    pub fn duration(&self) -> Option<std::time::Duration> {
        match (self.start_time, self.end_time) {
            (Some(start), Some(end)) => end.duration_since(start).ok(),
            _ => None,
        }
    }

    /// Check if the command is currently running (has start time but no end time)
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.start_time.is_some() && self.end_time.is_none()
    }

    /// Check if the command completed successfully (exit code 0)
    #[must_use]
    pub fn is_success(&self) -> bool {
        self.exit_code == Some(0)
    }

    /// Check if the command failed (non-zero exit code)
    #[must_use]
    pub fn is_failure(&self) -> bool {
        matches!(self.exit_code, Some(code) if code != 0)
    }

    /// Get the command output by referencing the screen row data
    #[must_use]
    pub fn output(&self, screen: &crate::Screen) -> Option<String> {
        screen.extract_command_output(self)
    }
}
