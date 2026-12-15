use super::identifier::editable_identifier;
use super::lexer::{is_line_comment_start, skip_block_comment, skip_line_comment, skip_quoted};

// These names can become function tokens even with whitespace before "(" under
// IGNORE_SPACE. Be conservative in every identifier position in this formatter.
// https://github.com/mysql/mysql-server/blob/mysql-8.4.13/sql/lex.h (SYM_FN)
const SPECIAL_FUNCTION_NAMES: &[&str] = &[
    "ADDDATE",
    "BIT_AND",
    "BIT_OR",
    "BIT_XOR",
    "CAST",
    "COUNT",
    "CURDATE",
    "CURTIME",
    "DATE_ADD",
    "DATE_SUB",
    "EXTRACT",
    "GROUP_CONCAT",
    "JSON_ARRAYAGG",
    "JSON_OBJECTAGG",
    "MAX",
    "MID",
    "MIN",
    "NOW",
    "POSITION",
    "SESSION_USER",
    "ST_COLLECT",
    "STD",
    "STDDEV",
    "STDDEV_POP",
    "STDDEV_SAMP",
    "SUBDATE",
    "SUBSTR",
    "SUBSTRING",
    "SUM",
    "SYSDATE",
    "SYSTEM_USER",
    "TRIM",
    "VARIANCE",
    "VAR_POP",
    "VAR_SAMP",
];

#[derive(Clone, Copy)]
struct Token<'a> {
    start: usize,
    text: &'a str,
}

/// The Inspector only shortens declared object/column names and simple key
/// parts. Keep view bodies, expressions, table options and opaque SQL verbatim.
#[expect(
    clippy::redundant_pub_crate,
    reason = "The domain DDL entry point uses this helper without exposing it as public API"
)]
pub(crate) fn format_inspector_ddl(ddl: &str) -> String {
    let Some(tokens) = tokenize(ddl) else {
        return ddl.to_owned();
    };
    let mut edits = Vec::new();
    if words(&tokens, &["CREATE", "TABLE"]) {
        let mut names = &tokens[2..];
        if words(names, &["IF", "NOT", "EXISTS"]) {
            names = &names[3..];
        }
        let rest = qualified_name(names, &mut edits);
        if let Some((parts, _)) = definition_list(rest) {
            for part in parts {
                shorten_table_definition(part, &mut edits);
            }
        }
    } else if let Some(names) = view_name_tokens(&tokens) {
        let rest = qualified_name(names, &mut edits);
        if let Some((columns, tail)) = definition_list(rest)
            && word(tail, "AS")
        {
            shorten_column_names(columns, &mut edits);
        }
    }
    without_unnecessary_quotes(ddl, &edits)
}

fn tokenize(ddl: &str) -> Option<Vec<Token<'_>>> {
    let bytes = ddl.as_bytes();
    let mut tokens = Vec::new();
    let mut cursor = 0;
    while let Some(&byte) = bytes.get(cursor) {
        let start = cursor;
        cursor = match byte {
            byte if byte.is_ascii_whitespace() => {
                cursor += 1;
                continue;
            }
            _ if is_line_comment_start(bytes, cursor)
                || (bytes.get(cursor..cursor + 2) == Some(b"--")
                    && bytes.get(cursor + 2).is_some_and(u8::is_ascii_control)) =>
            {
                cursor = skip_line_comment(bytes, cursor);
                continue;
            }
            b'/' if bytes.get(cursor + 1) == Some(&b'*') => {
                let end = skip_block_comment(bytes, cursor).ok()?;
                // Executable comments may change the visible grammar. Stop
                // parsing there; if inside a definition list it won't close.
                if bytes.get(cursor + 2) == Some(&b'!') {
                    break;
                }
                cursor = end;
                continue;
            }
            b'\'' | b'"' | b'`' => unambiguous_quote_end(bytes, cursor, byte)?,
            byte if is_word_byte(byte) => {
                let length = bytes[cursor..]
                    .iter()
                    .take_while(|b| is_word_byte(**b))
                    .count();
                cursor + length
            }
            _ => cursor + 1,
        };
        tokens.push(Token {
            start,
            text: &ddl[start..cursor],
        });
    }
    Some(tokens)
}

// The adapter rejects NO_BACKSLASH_ESCAPES, but still avoid rewriting source
// that might have different token boundaries when copied into another client.
fn unambiguous_quote_end(bytes: &[u8], start: usize, quote: u8) -> Option<usize> {
    let end = skip_quoted(bytes, start, quote).ok()?;
    if quote == b'`' {
        return Some(end);
    }
    let mut cursor = start + 1;
    while cursor < end {
        if bytes[cursor] == quote {
            if bytes.get(cursor + 1) == Some(&quote) {
                cursor += 2;
                continue;
            }
            return (cursor + 1 == end).then_some(end);
        }
        cursor += 1;
    }
    None
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii()
}

fn words(tokens: &[Token<'_>], expected: &[&str]) -> bool {
    tokens.len() >= expected.len()
        && tokens
            .iter()
            .zip(expected)
            .all(|(token, expected)| token.text.eq_ignore_ascii_case(expected))
}

fn word(tokens: &[Token<'_>], expected: &str) -> bool {
    words(tokens, &[expected])
}

fn is_name(token: &Token<'_>) -> bool {
    token.text.starts_with('`') || token.text.bytes().all(is_word_byte)
}

fn qualified_name<'a, 'b>(tokens: &'a [Token<'b>], edits: &mut Vec<Token<'b>>) -> &'a [Token<'b>] {
    let Some(first) = tokens.first().filter(|token| is_name(token)) else {
        return tokens;
    };
    edits.push(*first);
    match tokens.get(1..) {
        Some([dot, second, remaining @ ..]) if dot.text == "." && is_name(second) => {
            edits.push(*second);
            remaining
        }
        _ => &tokens[1..],
    }
}

fn view_name_tokens<'a, 'b>(tokens: &'a [Token<'b>]) -> Option<&'a [Token<'b>]> {
    if !word(tokens, "CREATE") {
        return None;
    }
    let mut rest = &tokens[1..];
    if words(rest, &["OR", "REPLACE"]) {
        rest = &rest[2..];
    }
    if words(rest, &["ALGORITHM", "="]) {
        rest = rest.get(3..)?;
    }
    if words(rest, &["DEFINER", "="]) {
        // SHOW CREATE VIEW uses user@host; neither is an object name.
        if rest.get(3)?.text != "@" {
            return None;
        }
        rest = rest.get(5..)?;
    }
    if words(rest, &["SQL", "SECURITY"]) {
        rest = rest.get(3..)?;
    }
    word(rest, "VIEW").then(|| &rest[1..])
}

type Definitions<'a, 'b> = (Vec<&'a [Token<'b>]>, &'a [Token<'b>]);

fn definition_list<'a, 'b>(tokens: &'a [Token<'b>]) -> Option<Definitions<'a, 'b>> {
    if !word(tokens, "(") {
        return None;
    }
    let mut depth = 1usize;
    let mut start = 1;
    let mut items = Vec::new();
    for (index, token) in tokens.iter().enumerate().skip(1) {
        match token.text {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    items.push(&tokens[start..index]);
                    return Some((items, &tokens[index + 1..]));
                }
            }
            "," if depth == 1 => {
                items.push(&tokens[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    None
}

fn shorten_table_definition<'a>(tokens: &[Token<'a>], edits: &mut Vec<Token<'a>>) {
    let mut rest = tokens;
    if rest
        .first()
        .is_some_and(|token| token.text.starts_with('`'))
    {
        // A quoted first token in a CREATE TABLE definition is a column name.
        edits.push(rest[0]);
        return;
    }
    if word(rest, "CONSTRAINT") {
        rest = &rest[1..];
        if !["PRIMARY", "UNIQUE", "FOREIGN", "CHECK"]
            .iter()
            .any(|keyword| word(rest, keyword))
        {
            rest = qualified_name(rest, edits);
        }
    }
    if ["PRIMARY", "UNIQUE", "FOREIGN", "FULLTEXT", "SPATIAL"]
        .iter()
        .any(|keyword| word(rest, keyword))
    {
        rest = &rest[1..];
    }
    if !word(rest, "KEY") && !word(rest, "INDEX") {
        return;
    }
    rest = &rest[1..];
    if !word(rest, "USING") {
        rest = qualified_name(rest, edits);
    }
    if word(rest, "USING") {
        let Some(after_using) = rest.get(2..) else {
            return;
        };
        rest = after_using;
    }
    let Some((parts, rest)) = definition_list(rest) else {
        return;
    };
    shorten_column_names(parts, edits);
    if word(rest, "REFERENCES") {
        let rest = qualified_name(&rest[1..], edits);
        if let Some((columns, _)) = definition_list(rest) {
            shorten_column_names(columns, edits);
        }
    }
}

fn shorten_column_names<'a>(parts: Vec<&[Token<'a>]>, edits: &mut Vec<Token<'a>>) {
    // Functional key parts begin with a parenthesis, not an identifier.
    edits.extend(
        parts
            .into_iter()
            .filter_map(|part| part.first())
            .filter(|token| is_name(token))
            .copied(),
    );
}

fn without_unnecessary_quotes(ddl: &str, edits: &[Token<'_>]) -> String {
    let mut output = String::with_capacity(ddl.len());
    let mut copied = 0;
    for token in edits {
        let Some(name) = token
            .text
            .strip_prefix('`')
            .and_then(|text| text.strip_suffix('`'))
        else {
            continue;
        };
        let end = token.start + token.text.len();
        if token
            .start
            .checked_sub(1)
            .and_then(|index| ddl.as_bytes().get(index))
            .is_some_and(|byte| is_word_byte(*byte))
            || ddl
                .as_bytes()
                .get(end)
                .is_some_and(|byte| is_word_byte(*byte))
            || SPECIAL_FUNCTION_NAMES
                .iter()
                .any(|word| name.eq_ignore_ascii_case(word))
            || editable_identifier(name) != name
        {
            continue;
        }
        output.push_str(&ddl[copied..token.start]);
        output.push_str(name);
        copied = end;
    }
    output.push_str(&ddl[copied..]);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_regular_table_names_columns_indexes_and_references() {
        let ddl = "CREATE TABLE `app`.`ChildRows` (\n  `id` int,\n  `parent_id` int,\n  PRIMARY KEY (`id`),\n  KEY `parent_lookup` (`parent_id` DESC),\n  CONSTRAINT `parent_fk` FOREIGN KEY (`parent_id`) REFERENCES `auth`.`parents` (`id`)\n) ENGINE=InnoDB";
        assert_eq!(
            format_inspector_ddl(ddl),
            "CREATE TABLE app.ChildRows (\n  id int,\n  parent_id int,\n  PRIMARY KEY (id),\n  KEY parent_lookup (parent_id DESC),\n  CONSTRAINT parent_fk FOREIGN KEY (parent_id) REFERENCES auth.parents (id)\n) ENGINE=InnoDB"
        );
    }

    #[test]
    fn preserves_required_quotes_and_ambiguous_tokens() {
        let ddl = "CREATE TABLE `count` (`select` int, `_utF8Mb4` int, `a.b` int, `space name` int, `x``y` int, `商品` int, `1e3` int, `id` int)";
        assert_eq!(format_inspector_ddl(ddl), ddl.replace("`id`", "id"));
        let ddl = "CREATE TABLE`users` (`id`int)";
        assert_eq!(format_inspector_ddl(ddl), ddl);
    }

    #[test]
    fn preserves_comments_defaults_and_mysql_expressions() {
        let ddl = "CREATE TABLE `test` (\n  /* `comment` */ `id` int,\n  `text_col` varchar(40) DEFAULT '`text` and ''quoted words'' tail' COMMENT '`column comment`',\n  `calc` int GENERATED ALWAYS AS ((`id` + 1)) STORED,\n  `gen_default` int DEFAULT ((`id` + 1)),\n  CHECK ((`id` > 0)),\n  KEY `calc_lookup` ((`id` + 1))\n) COMMENT='`table comment`' /* text `unchanged` */ /*!50100 PARTITION BY HASH (`id`) */";
        assert_eq!(
            format_inspector_ddl(ddl),
            "CREATE TABLE test (\n  /* `comment` */ id int,\n  text_col varchar(40) DEFAULT '`text` and ''quoted words'' tail' COMMENT '`column comment`',\n  calc int GENERATED ALWAYS AS ((`id` + 1)) STORED,\n  gen_default int DEFAULT ((`id` + 1)),\n  CHECK ((`id` > 0)),\n  KEY calc_lookup ((`id` + 1))\n) COMMENT='`table comment`' /* text `unchanged` */ /*!50100 PARTITION BY HASH (`id`) */"
        );
    }

    #[test]
    fn preserves_view_definer_and_query_body() {
        let ddl = "CREATE ALGORITHM=UNDEFINED DEFINER=`alice`@`localhost` SQL SECURITY DEFINER VIEW `app`.`sample_view` (`result`) AS select `app`.`items`.`id` AS `result` from `app`.`items` WITH CASCADED CHECK OPTION";
        assert_eq!(
            format_inspector_ddl(ddl),
            "CREATE ALGORITHM=UNDEFINED DEFINER=`alice`@`localhost` SQL SECURITY DEFINER VIEW app.sample_view (result) AS select `app`.`items`.`id` AS `result` from `app`.`items` WITH CASCADED CHECK OPTION"
        );
    }

    #[test]
    fn leaves_unfamiliar_or_ambiguous_source_intact() {
        for ddl in [
            "CREATE TRIGGER `trig` BEFORE UPDATE ON `users` FOR EACH ROW SET NEW.`id` = 1",
            "CREATE TABLE `test` (`id` text DEFAULT 'it\\'s `text`')",
            "CREATE TABLE `test` (`id` text DEFAULT 'unterminated",
            "/*!`special`*/ CREATE TABLE `test` (`id` int)",
        ] {
            assert_eq!(format_inspector_ddl(ddl), ddl);
        }
    }
}
