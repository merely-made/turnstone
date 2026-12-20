use super::*;

impl From<Usage> for DiskUsage {
    fn from(v: Usage) -> Self {
        Self {
            decisions: v.decisions,
            tool_calls: v.tool_calls,
            tokens: v.tokens,
            elapsed_ms: v.elapsed_ms,
            consecutive_failures: v.consecutive_failures,
        }
    }
}
