use std::sync::LazyLock;

use crate::model::sql_editor::modal::SqlModalTab;
use crate::ports::inbound::{Key, KeyCombo};
use crate::update::action::{Action, ModalKind, ScrollTarget};

use super::model::{Binding, Row, hints};
use super::scroll::line_scroll;
use super::{Hint, HintSurface, KeyContext};

pub(super) static PLAN: LazyLock<Vec<Row>> = LazyLock::new(|| rows(SqlModalTab::Plan));
pub(super) static COMPARE: LazyLock<Vec<Row>> = LazyLock::new(|| rows(SqlModalTab::Compare));

fn rows(tab: SqlModalTab) -> Vec<Row> {
    let mut rows = Vec::new();
    rows.push(Row::new(
        vec![
            Binding::action(Action::ExplainRequest, &[KeyCombo::ctrl(Key::Char('e'))])
                .ide(&[KeyCombo::plain(Key::Char('E'))]),
        ],
        "Explain",
        "Run EXPLAIN on current query",
        &[
            HintSurface::Current,
            HintSurface::Advanced,
            HintSurface::ExplainPlaceholder,
        ],
    ));
    rows.push(Row::new(
        vec![Binding::with_alt(
            Action::ExplainAnalyzeRequest,
            Key::Char('e'),
        )],
        "Analyze",
        "Run EXPLAIN ANALYZE on current query",
        &[HintSurface::Current, HintSurface::Advanced],
    ));
    if tab == SqlModalTab::Compare {
        rows.push(Row::new(
            vec![Binding::action(
                Action::CompareEditQuery,
                &[KeyCombo::plain(Key::Char('e'))],
            )],
            "Edit",
            "Edit query in SQL tab",
            &[
                HintSurface::Border,
                HintSurface::Current,
                HintSurface::Advanced,
            ],
        ));
    }
    rows.push(Row {
        bindings: vec![Binding::no_ctrl_alt(Action::SqlModalYank, Key::Char('y'))],
        short: "Yank",
        description: "Copy to clipboard",
        dynamic_label: None,
        visible: if tab == SqlModalTab::Compare {
            Some(|context, surface| surface != HintSurface::Border || context.sql_compare_can_yank)
        } else {
            None
        },
        surfaces: vec![
            HintSurface::Border,
            HintSurface::Current,
            HintSurface::Advanced,
        ],
    });
    rows.push(Row {
        bindings: vec![
            Binding::action(Action::SqlModalNextTab, &[KeyCombo::plain(Key::Tab)]),
            Binding::no_ctrl_alt(Action::SqlModalPrevTab, Key::BackTab),
        ],
        short: "Switch",
        description: "Switch tab",

        dynamic_label: None,
        visible: Some(|context, surface| {
            surface != HintSurface::Border || context.sql_has_multiple_tabs
        }),
        surfaces: [
            HintSurface::Border,
            HintSurface::Current,
            HintSurface::Advanced,
        ]
        .to_vec(),
    });
    let target = if tab == SqlModalTab::Plan {
        ScrollTarget::ExplainPlan
    } else {
        ScrollTarget::ExplainCompare
    };
    let mut scroll = line_scroll(target);
    scroll.description = if tab == SqlModalTab::Plan {
        "Scroll plan text"
    } else {
        "Scroll comparison text"
    };
    scroll.surfaces = [HintSurface::Current, HintSurface::Advanced].to_vec();
    rows.push(scroll);
    rows.push(Row::new(
        vec![Binding::action(
            Action::CloseModal(ModalKind::SqlModal),
            &[KeyCombo::plain(Key::Esc), KeyCombo::plain(Key::Char('q'))],
        )],
        "Close",
        "Close editor",
        &[
            HintSurface::Border,
            HintSurface::Current,
            HintSurface::Advanced,
            HintSurface::Editing,
        ],
    ));
    rows
}

pub(super) fn active_rows(context: &KeyContext) -> Option<&'static [Row]> {
    Some(match context.sql_tab? {
        SqlModalTab::Sql => &super::sql_edit::ROWS,
        SqlModalTab::Plan => &PLAN,
        SqlModalTab::Compare => &COMPARE,
    })
}

pub fn sql_view_hints(surface: HintSurface, context: &KeyContext) -> Vec<Hint> {
    active_rows(context).map_or_else(Vec::new, |rows| hints(rows, context, surface))
}
