use std::sync::LazyLock;

use crate::ports::inbound::{Key, KeyCombo, Modifiers};
use crate::update::action::{
    Action, CursorMove, DetailTarget, ExternalEditorTarget, InputTarget, ModalKind, SearchStep,
};

use super::HintSurface;
use super::common::consume_readline;
use super::model::{Binding, Row};

pub(super) static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    let target = InputTarget::JsonEdit;
    let actions = &[
        HintSurface::Border,
        HintSurface::Current,
        HintSurface::Editing,
    ];
    let search = |step| Action::DetailSearch {
        target: DetailTarget::JsonDetail,
        step,
    };
    let mut rows = vec![
        Row::new(
            vec![Binding::action(
                Action::OpenExternalEditor(ExternalEditorTarget::JsonbEditor),
                &[KeyCombo::ctrl(Key::Char('e'))],
            )],
            "External Edit",
            "Edit JSON in $EDITOR",
            actions,
        ),
        Row::new(
            vec![Binding::with_ctrl(
                search(SearchStep::Enter),
                Key::Char('f'),
            )],
            "Search",
            "Search JSON draft",
            actions,
        ),
        Row::new(
            vec![
                Binding::action(search(SearchStep::Next), &[KeyCombo::plain(Key::F(3))]),
                Binding::action(
                    search(SearchStep::Prev),
                    &[KeyCombo {
                        key: Key::F(3),
                        modifiers: Modifiers::SHIFT,
                    }],
                ),
            ],
            "Next/Prev",
            "Jump to next / previous JSON search result",
            &[HintSurface::Current, HintSurface::Advanced],
        ),
        Row::new(
            vec![Binding::with_ctrl(
                Action::DetailYankAll(DetailTarget::JsonDetail),
                Key::Char('y'),
            )],
            "Copy",
            "Copy JSON draft",
            &[HintSurface::Current, HintSurface::Editing],
        ),
        Row::new(
            vec![Binding::no_ctrl_alt(
                Action::CloseModal(ModalKind::JsonDetail),
                Key::Esc,
            )],
            "Keep draft",
            "Return to the grid with the JSON draft",
            actions,
        ),
        Row::new(
            vec![Binding::with_ctrl(Action::JsonDiscardEdit, Key::Char('g'))],
            "Discard edits",
            "Return to the grid without staging JSON edits",
            actions,
        ),
    ];
    rows.extend(consume_readline(target));
    rows.push(Row::new(
        [
            (Key::Left, CursorMove::Left),
            (Key::Right, CursorMove::Right),
            (Key::Up, CursorMove::Up),
            (Key::Down, CursorMove::Down),
        ]
        .into_iter()
        .map(|(key, direction)| {
            Binding::any_modifiers(Action::TextMoveCursor { target, direction }, key)
        })
        .collect(),
        "Move",
        "Move cursor",
        &[
            HintSurface::Footer,
            HintSurface::Current,
            HintSurface::Editing,
        ],
    ));
    rows.push(Row::new(
        [
            (Key::Home, CursorMove::LineStart),
            (Key::End, CursorMove::LineEnd),
        ]
        .into_iter()
        .map(|(key, direction)| {
            Binding::any_modifiers(Action::TextMoveCursor { target, direction }, key)
        })
        .collect(),
        "Line",
        "Line start/end",
        &[
            HintSurface::Footer,
            HintSurface::Current,
            HintSurface::Editing,
        ],
    ));
    for (key, action) in [
        (Key::Backspace, Action::TextBackspace { target }),
        (Key::Delete, Action::TextDelete { target }),
        (Key::Enter, Action::TextInput { target, ch: '\n' }),
        (Key::Tab, Action::TextInput { target, ch: '\t' }),
    ] {
        rows.push(Row::new(
            vec![Binding::any_modifiers(action, key)],
            "",
            "",
            &[],
        ));
    }
    rows.push(Row::new(vec![Binding::text(target)], "", "", &[]));
    rows
});
