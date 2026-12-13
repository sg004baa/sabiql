mod sqlite_diagnostics_binding {
    use std::sync::Arc;

    use crate::app::model::app_state::AppState;
    use crate::app::model::shared::focused_pane::FocusedPane;
    use crate::app::ports::inbound::InputEvent;
    use crate::app::update::action::{
        Action, ModalKind, ScrollAmount, ScrollDirection, ScrollTarget,
    };
    use crate::app::update::input::handle_event;
    use crate::domain::connection::ConnectionEndpoint;
    use crate::domain::{ConnectionId, SqliteConnectionConfig};
    use crate::event::key_translator::translate;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn sqlite_connected_state() -> AppState {
        let mut state = AppState::new("test".to_string());
        state.session.activate_connection(
            &ConnectionId::new(),
            "sqlite",
            &Arc::new(ConnectionEndpoint::SQLite(
                SqliteConnectionConfig::new("sqlite:///tmp/app.db").unwrap(),
            )),
        );
        state
    }

    #[test]
    fn translated_ctrl_shift_uppercase_d_opens_diagnostics() {
        let state = sqlite_connected_state();
        let combo = translate(KeyEvent::new(
            KeyCode::Char('D'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ));

        let result = handle_event(InputEvent::Key(combo), &state);

        assert!(matches!(
            result,
            Action::OpenModal(ModalKind::SqliteDiagnostics)
        ));
    }

    #[test]
    fn translated_ctrl_d_still_half_page_scrolls_on_result() {
        let mut state = sqlite_connected_state();
        state.focus_pane(FocusedPane::Result);
        let combo = translate(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL));

        let result = handle_event(InputEvent::Key(combo), &state);

        assert!(matches!(
            result,
            Action::Scroll {
                target: ScrollTarget::Result,
                direction: ScrollDirection::Down,
                amount: ScrollAmount::HalfPage
            }
        ));
    }
}

mod text_input_rendering {
    use crate::app::model::shared::cursor::CursorMove;
    use crate::app::model::shared::text_input::TextInputState;
    use crate::primitives::atoms::text_cursor_spans;
    use crate::theme::DEFAULT_THEME;

    fn spans_to_strings(spans: &[ratatui::text::Span<'_>]) -> Vec<String> {
        spans.iter().map(|span| span.content.to_string()).collect()
    }

    #[test]
    fn grapheme_cursor_tracks_single_line_edits() {
        let mut input = TextInputState::new("e\u{301}👩‍💻x", 0);
        input.move_cursor(CursorMove::Right);
        let spans = text_cursor_spans(input.content(), input.cursor(), 0, 10, &DEFAULT_THEME);
        assert_eq!(spans_to_strings(&spans), vec!["e\u{301}", "👩‍💻", "x"]);
        input.delete();
        let spans = text_cursor_spans(input.content(), input.cursor(), 0, 10, &DEFAULT_THEME);
        assert_eq!(spans_to_strings(&spans), vec!["e\u{301}", "x", ""]);
        input.backspace();
        assert_eq!(input.content(), "x");
    }
}
