use rusqlite::types::Type;
use rusqlite::{Connection, Row};
use time::Date;
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;

use crate::GraphResult;

const DAY: &[BorrowedFormatItem<'_>] = format_description!("[year]-[month]-[day]");

pub(crate) fn day_to_string(day: Date) -> String {
    day.format(DAY).expect("a date always has a year, month and day")
}

pub(crate) fn parse_day(text: &str) -> Result<Date, String> {
    Date::parse(text, DAY).map_err(|_| format!("not a day: {text}"))
}

pub(crate) fn day_column(row: &Row, column: usize) -> rusqlite::Result<Date> {
    parse_day(&row.get::<_, String>(column)?).map_err(|e| conversion(column, e))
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
