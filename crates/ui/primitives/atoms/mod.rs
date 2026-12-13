pub(crate) mod icon;
pub(crate) use crate::sql_highlight::{highlight_sql, highlight_sql_viewport_spans_at};
pub(crate) use sabiql_tui_kit::primitives::atoms::{scroll_indicator, status_message};

pub(crate) use icon::Icon;
pub(crate) use sabiql_tui_kit::primitives::atoms::{
    CursorKind, ModalTextSurface, apply_yank_flash, build_modal_text_surface_lines,
    build_modal_text_surface_lines_at, key_chip, panel_block, panel_block_highlight,
    render_empty_state, render_modal_text_surface, render_modal_text_surface_window,
    set_terminal_cursor, spinner_char, text_cursor_spans, text_cursor_spans_with_kind,
    yank_flash_style,
};
