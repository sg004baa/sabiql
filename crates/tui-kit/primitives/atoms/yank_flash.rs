use ratatui::style::Style;
use ratatui::text::Line;

use crate::theme::ThemePalette;

pub fn yank_flash_style(theme: &ThemePalette) -> Style {
    Style::default()
        .fg(theme.component.feedback.yank_flash_fg)
        .bg(theme.component.feedback.yank_flash_bg)
}

pub fn apply_yank_flash(lines: &mut [Line], active: bool, theme: &ThemePalette) {
    if !active {
        return;
    }
    let flash_style = yank_flash_style(theme);
    for line in lines {
        *line = std::mem::take(line).style(flash_style);
    }
}
