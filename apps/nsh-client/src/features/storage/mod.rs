//! Local image inventory, estimates and storage operations.
use crate::{
    features::backup::workflow::{self, Failure, Status},
    infrastructure::{photos, tasks},
};
use nsh_core::prelude::*;
use std::sync::Arc;

mod index;
mod jobs;
pub(crate) mod ui;

use index::{Item, Usage};
use jobs::Action;

fn usage() -> Signal<Option<Arc<Usage>>> {
    global()
}
