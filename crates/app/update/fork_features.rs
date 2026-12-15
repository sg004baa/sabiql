use std::time::Instant;

use crate::cmd::effect::Effect;
use crate::domain::generated_sql::{GenerateSqlKind, generate_sql};
use crate::model::app_state::AppState;
use crate::model::shared::input_mode::InputMode;
use crate::policy::write::write_guardrails::stable_row_identity_for_preview;
use crate::update::action::{Action, ExternalEditorTarget, ListMotion, ListTarget, ModalKind};
use crate::update::browse::result::json::replace_json_draft;

pub(super) fn reduce(state: &mut AppState, action: &Action, _now: Instant) -> Option<Vec<Effect>> {
    if let Some(effects) = super::connection::file_picker::reduce(state, action) {
        return Some(effects);
    }
    match action {
        Action::ToggleMarkedRow => {
            if let Some(row) = state.result_interaction.selection().row() {
                state.result_interaction.toggle_marked_row(row);
            }
        }
        Action::ClearMarkedRows => state.result_interaction.clear_marked_rows(),
        Action::OpenModal(ModalKind::GenerateSqlMenu) => {
            state.ui.table_picker_mut().clear_filter_and_reset();
            state.modal.set_mode(InputMode::GenerateSqlMenu);
        }
        Action::CloseModal(ModalKind::GenerateSqlMenu) => state.modal.set_mode(InputMode::Normal),
        Action::ListSelect {
            target: ListTarget::GenerateSqlMenu,
            motion,
        } => {
            let current = state.ui.table_picker().selected();
            let selected = match motion {
                ListMotion::Next => (current + 1).min(3),
                ListMotion::Previous => current.saturating_sub(1),
            };
            state.ui.table_picker_mut().set_selection(selected);
        }
        Action::GenerateSql(kind) => {
            if let Some(sql) = sql_for_selection(state, *kind) {
                state.sql_modal.load_query_for_editing(sql);
                state.modal.set_mode(InputMode::SqlModal);
                state.result_interaction.clear_marked_rows();
            } else {
                state.modal.set_mode(InputMode::Normal);
                state.messages.set_error("SQL generation requires selected table rows and a complete primary key for SELECT, UPDATE and DELETE".to_string());
            }
        }
        Action::OpenExternalEditor(target) => {
            let content = match target {
                ExternalEditorTarget::SqlEditor if state.sql_editor_active() => {
                    state.sql_modal.editor().content().to_string()
                }
                ExternalEditorTarget::JsonbEditor
                    if state.input_mode() == InputMode::JsonEdit
                        && state.json_detail.is_active()
                        && !state.json_detail.search().is_active() =>
                {
                    state.json_detail.editor().content().to_string()
                }
                _ => return Some(vec![]),
            };
            return Some(vec![Effect::OpenExternalEditor {
                target: *target,
                content,
            }]);
        }
        Action::ExternalEditorFinished {
            target: ExternalEditorTarget::SqlEditor,
            content,
        } => {
            state.sql_modal.dismiss_completion();
            state.sql_modal.load_query_for_editing(content.clone());
        }
        Action::ExternalEditorFinished {
            target: ExternalEditorTarget::JsonbEditor,
            content,
        } => {
            if state.input_mode() == InputMode::JsonEdit && state.json_detail.is_active() {
                replace_json_draft(state, content.clone());
            }
        }
        Action::ExternalEditorFailed(error) => state.messages.set_error(error.to_string()),
        _ => return None,
    }
    Some(vec![])
}

fn sql_for_selection(state: &AppState, kind: GenerateSqlKind) -> Option<String> {
    // Ad-hoc or historic results may not represent the table named by pagination.
    if !state.query.can_edit_visible_result() {
        return None;
    }
    let result = state.query.visible_result()?;
    let indices = if state.result_interaction.marked_rows().is_empty() {
        vec![state.result_interaction.selection().row()?]
    } else {
        state
            .result_interaction
            .marked_rows()
            .iter()
            .copied()
            .collect()
    };
    let rows = indices
        .iter()
        .map(|row| result.values().get(*row).cloned())
        .collect::<Option<Vec<_>>>()?;
    let identities = if kind == GenerateSqlKind::Insert {
        Vec::new()
    } else {
        let detail = state.session.table_detail()?;
        if detail.schema != state.query.pagination.schema()
            || detail.name != state.query.pagination.table()
        {
            return None;
        }
        let identity = stable_row_identity_for_preview(detail, result)?;
        indices
            .iter()
            .map(|row| identity.identity_pairs_for_row(result, *row))
            .collect::<Option<Vec<_>>>()?
    };
    let schema = state.query.pagination.schema();
    let table = state.query.pagination.table();
    if table.is_empty() {
        return None;
    }
    generate_sql(
        state.session.active_database_type_or_default(),
        kind,
        schema,
        table,
        &result.columns,
        &rows,
        &identities,
    )
}

#[cfg(test)]
mod tests {
    use crate::domain::ConnectionId;
    use crate::model::browse::json_detail::JsonDetailState;
    use crate::test_support::endpoint;
    use std::sync::Arc;

    use super::*;
    use crate::domain::{
        QueryResult, QuerySource, QueryValue, Table, TableKindInfo, TableStorageAttributes,
    };
    use crate::model::sql_editor::modal::SqlModalStatus;
    use crate::ports::inbound::{Key, KeyCombo};
    use crate::update::action::{CursorMove, InputTarget};
    use crate::update::input::keymap::{KeyContext, key_action};

    #[test]
    fn file_picker_moves_filter_cursor_without_changing_selection() {
        let mut state = AppState::new("test".to_string());
        state.modal.set_mode(InputMode::FilePicker);
        assert!(matches!(
            key_action(KeyCombo::plain(Key::Left), &KeyContext::from_state(&state),),
            Action::TextMoveCursor {
                target: InputTarget::FilePickerFilter,
                direction: CursorMove::Left,
            }
        ));
    }

    #[test]
    fn generate_sql_menu_supports_control_navigation() {
        let mut state = AppState::new("test".to_string());
        state.modal.set_mode(InputMode::GenerateSqlMenu);
        assert!(matches!(
            key_action(
                KeyCombo::ctrl(Key::Char('n')),
                &KeyContext::from_state(&state),
            ),
            Action::ListSelect {
                target: ListTarget::GenerateSqlMenu,
                motion: ListMotion::Next,
            }
        ));
        assert!(matches!(
            key_action(
                KeyCombo::ctrl(Key::Char('q')),
                &KeyContext::from_state(&state),
            ),
            Action::None
        ));
    }

    fn preview_state() -> AppState {
        let mut state = AppState::new("test".to_string());
        state.query.pagination.reset_for_table("public", "users");
        state
            .query
            .set_current_result(Arc::new(QueryResult::success_with_values(
                "SELECT id, name FROM public.users".to_string(),
                vec!["id".to_string(), "name".to_string()],
                vec![
                    vec![QueryValue::text("1"), QueryValue::text("alice")],
                    vec![QueryValue::text("2"), QueryValue::text("bob")],
                ],
                1,
                QuerySource::Preview,
            )));
        state.session.set_table_detail_raw(Some(Table {
            schema: "public".to_string(),
            name: "users".to_string(),
            owner: None,
            columns: vec![],
            primary_key: Some(vec!["id".to_string()]),
            foreign_keys: vec![],
            indexes: vec![],
            rls: None,
            triggers: vec![],
            row_count_estimate: None,
            comment: None,
            source_ddl: None,
            storage_attributes: TableStorageAttributes::default(),
            kind_info: TableKindInfo::default(),
        }));
        state.result_interaction.activate_cell(0, 0);
        state
    }

    #[test]
    fn marked_rows_generate_editable_sql_without_executing_it() {
        let mut state = preview_state();
        state.result_interaction.toggle_marked_row(0);
        state.result_interaction.toggle_marked_row(1);
        let effects = reduce(
            &mut state,
            &Action::GenerateSql(GenerateSqlKind::Delete),
            Instant::now(),
        )
        .unwrap();
        assert!(effects.is_empty());
        assert_eq!(state.input_mode(), InputMode::SqlModal);
        assert!(state.sql_modal.editor().content().contains("\"id\" = '1'"));
        assert!(state.sql_modal.editor().content().contains("\"id\" = '2'"));
        assert!(state.result_interaction.marked_rows().is_empty());
        assert!(matches!(state.sql_modal.status(), SqlModalStatus::Ready));
    }

    #[test]
    fn adhoc_results_cannot_generate_sql_for_a_stale_table() {
        let mut state = preview_state();
        state
            .query
            .set_current_result(Arc::new(QueryResult::success_with_values(
                "SELECT name FROM unrelated".to_string(),
                vec!["name".to_string()],
                vec![vec![QueryValue::text("other")]],
                1,
                QuerySource::Adhoc,
            )));
        assert!(sql_for_selection(&state, GenerateSqlKind::Insert).is_none());
    }

    #[test]
    fn external_editor_round_trip_keeps_sql_unexecuted_and_validates_json() {
        let mut state = AppState::new("test".to_string());
        state.modal.set_mode(InputMode::SqlModal);
        state
            .sql_modal
            .load_query_for_editing("SELECT 1".to_string());
        let effects = reduce(
            &mut state,
            &Action::OpenExternalEditor(ExternalEditorTarget::SqlEditor),
            Instant::now(),
        )
        .unwrap();
        assert!(
            matches!(effects.as_slice(), [Effect::OpenExternalEditor { content, .. }] if content == "SELECT 1")
        );
        let effects = reduce(
            &mut state,
            &Action::ExternalEditorFinished {
                target: ExternalEditorTarget::SqlEditor,
                content: "DELETE FROM users".to_string(),
            },
            Instant::now(),
        )
        .unwrap();
        assert!(effects.is_empty());
        assert_eq!(state.sql_modal.editor().content(), "DELETE FROM users");
        assert!(matches!(state.sql_modal.status(), SqlModalStatus::Ready));
        state.session.activate_connection(
            &ConnectionId::new(),
            "postgres",
            &endpoint::postgres("postgres://localhost/test"),
        );
        state.json_detail = JsonDetailState::open(0, 0, "settings".into(), "{}".into());
        state.modal.set_mode(InputMode::JsonEdit);
        reduce(
            &mut state,
            &Action::ExternalEditorFinished {
                target: ExternalEditorTarget::JsonbEditor,
                content: "{invalid".to_string(),
            },
            Instant::now(),
        );
        assert!(state.json_detail.validation_error().is_some());
    }
}
