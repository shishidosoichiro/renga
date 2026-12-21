//! The commands layer: one module per subcommand, and the helpers that
//! several handlers share.

/// `renga completions` and `renga __complete` handlers.
pub mod completions;
/// `renga create` handler.
pub mod create;
/// `renga done` handler.
pub mod done;
/// `renga edit` handler.
pub mod edit;
/// `renga in-progress` handler.
pub mod in_progress;
/// `renga info` handler.
pub mod info;
/// `renga init` handler.
pub mod init;
/// `renga list` handler.
pub mod list;
/// `renga migrate` handler.
pub mod migrate;
/// `renga pending` handler.
pub mod pending;
/// `renga reopen` handler.
pub mod reopen;
/// `renga show` handler.
pub mod show;
/// `renga update` handler.
pub mod update;
/// `renga validate` handler.
pub mod validate;

/// The current time as RFC 3339 with the local UTC offset, to the second
/// (e.g. `2026-12-18T14:03:00+09:00`).
///
/// The offset comes from the system time zone; when it cannot be found, the
/// time is written in UTC (`+00:00`).
pub(crate) fn now_rfc3339() -> String {
    jiff::ZonedDateTime::now()
        .strftime("%Y-%m-%dT%H:%M:%S%:z")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_rfc3339_has_seconds_and_an_offset() {
        let now = now_rfc3339();
        let ts: jiff::Timestamp = now.parse().unwrap();
        assert_eq!(ts.subsec_nanosecond(), 0);
        assert_eq!(now.len(), "2026-12-18T09:00:00+09:00".len(), "{now}");
    }
}
