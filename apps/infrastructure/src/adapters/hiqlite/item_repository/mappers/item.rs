use domain::Item;
use hiqlite::Param;
use shared::Error;
use uuid::Uuid;

use crate::models::item::ItemRow;

pub(crate) fn from_row(row: ItemRow) -> Result<Item, Error> {
    let id = Uuid::parse_str(&row.id)
        .map_err(|error| Error::Unexpected(format!("invalid stored item id: {error}")))?;
    Item::new(id, row.title, row.created_at)
        .map_err(|error| Error::Unexpected(format!("invalid stored item: {error}")))
}

pub(crate) fn to_row(item: &Item) -> ItemRow {
    ItemRow {
        id: item.id().to_string(),
        title: item.title().to_owned(),
        created_at: item.created_at(),
    }
}

pub(crate) fn insert_parameters(item: &Item) -> Vec<Param> {
    let row = to_row(item);
    vec![Param::from(row.id), Param::from(row.title), Param::from(row.created_at)]
}

pub(crate) fn update_parameters(item: &Item) -> Vec<Param> {
    let row = to_row(item);
    vec![Param::from(row.title), Param::from(row.id)]
}
