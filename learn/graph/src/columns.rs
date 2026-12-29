use rusqlite::types::Type;
use rusqlite::{Connection, Row};
use time::Date;

use crate::GraphResult;

pub(crate) use learn_core::day::format as day_to_string;

pub(crate) fn day_column(row: &Row, column: usize) -> rusqlite::Result<Date> {
    learn_core::day::parse(&row.get::<_, String>(column)?).map_err(|e| conversion(column, e))
}

pub(crate) fn named_column<T>(row: &Row, column: usize, from_name: fn(&str) -> Option<T>) -> rusqlite::Result<T> {
    let name: String = row.get(column)?;
    from_name(&name).ok_or_else(|| conversion(column, format!("unknown value {name}")))
}

pub(crate) fn conversion(column: usize, message: String) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(column, Type::Text, message.into())
}

pub(crate) fn collect<T>(
    db: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
    map: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> GraphResult<Vec<T>> {
    let mut statement = db.prepare_cached(sql)?;
    let rows = statement.query_map(params, map)?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}
