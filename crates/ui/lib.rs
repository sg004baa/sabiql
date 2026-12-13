#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "tests construct fixtures with real clock readings; purity is enforced on production code via the lib target"
    )
)]
#![cfg_attr(
    test,
    allow(
        unreachable_pub,
        reason = "test support visibility is excluded from production API measurement"
    )
)]

pub mod adapters;
pub mod shell;
pub(crate) mod sql_highlight;
pub use sabiql_tui_kit::{event, theme, tui};
#[allow(
    clippy::redundant_pub_crate,
    reason = "Explicit crate visibility keeps internal UI items compatible with unreachable_pub."
)]
pub(crate) mod features;

#[cfg(test)]
mod event_binding_tests;
#[allow(
    clippy::redundant_pub_crate,
    reason = "Explicit crate visibility keeps internal UI items compatible with unreachable_pub."
)]
pub(crate) mod primitives;
pub(crate) use sabiql_app as app;
pub(crate) use sabiql_domain as domain;
