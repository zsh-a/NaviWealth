//! Local image inventory, estimates and storage operations.
use crate::{
    features::backup::workflow::{self, Failure},
    infrastructure::{photos, tasks},
};
use nsh_core::prelude::*;
use std::sync::Arc;

mod index;
mod jobs;
pub(crate) mod ui;

use index::{Item, Usage};
use jobs::Action;

// The grid and size breakdown depend only on the inventory. Estimate
// checkpoints refresh actions without re-sorting or remounting thumbnails.
#[derive(Clone, Default, PartialEq)]
struct Inventory(Option<Arc<Usage>>);

fn inventory() -> Option<Arc<Usage>> {
    global::<Inventory>().with(|snapshot| snapshot.0.clone())
}

fn publish(data: Option<Arc<Usage>>) {
    batch(|| {
        global::<Inventory>().set(Inventory(data.clone()));
        usage().set(data);
    });
}

fn usage() -> Signal<Option<Arc<Usage>>> {
    global()
}
