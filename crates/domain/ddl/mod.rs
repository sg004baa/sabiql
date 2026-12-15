mod postgres;
mod sqlite;

use crate::{DatabaseType, Table, mysql_sql};

pub fn generate_ddl(database_type: DatabaseType, table: &Table) -> String {
    match database_type {
        DatabaseType::PostgreSQL => postgres::generate_ddl(table),
        DatabaseType::SQLite => sqlite::generate_ddl(table),
        DatabaseType::MySQL => table.source_ddl().unwrap_or_default().to_string(),
    }
}

/// DDL shown and copied in the Inspector. Leave the native source DDL intact.
pub fn inspector_ddl(database_type: DatabaseType, table: &Table) -> String {
    if database_type == DatabaseType::MySQL {
        mysql_sql::format_inspector_ddl(table.source_ddl().unwrap_or_default())
    } else {
        generate_ddl(database_type, table)
    }
}

#[cfg(test)]
mod tests {
    use super::{generate_ddl, inspector_ddl};
    use crate::DatabaseType;
    use crate::test_support::table;

    #[test]
    fn mysql_ddl_is_the_source_ddl() {
        let source_ddl = "CREATE TABLE `users` (`id` INT)";
        let mut table = table::minimal("app", "users");
        table.source_ddl = Some(source_ddl.to_string());

        assert_eq!(generate_ddl(DatabaseType::MySQL, &table), source_ddl);
        assert_eq!(
            inspector_ddl(DatabaseType::MySQL, &table),
            "CREATE TABLE users (id INT)"
        );
        assert_eq!(table.source_ddl(), Some(source_ddl));
        for engine in [DatabaseType::PostgreSQL, DatabaseType::SQLite] {
            assert_eq!(inspector_ddl(engine, &table), generate_ddl(engine, &table));
        }
    }
}
