use domain::Item;
use uuid::Uuid;

use crate::{
    CreateItemCommand,
    Error,
};

pub fn from_create(
    command: CreateItemCommand,
    id: Uuid,
    created_at: i64,
) -> Result<Item, Error> {
    Item::new(id, command.title, created_at)
}

pub fn to_create(item: &Item) -> CreateItemCommand {
    CreateItemCommand {
        title: item.title().to_owned(),
    }
}
