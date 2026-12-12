//! Durable receipt for one explicitly sent extension model task. It carries
//! the reviewed contract and checked result, not a provider reply or secret.
use navi_extensions::ModelTask;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::features::extensions::extension_proposal::ExtensionReceipt;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelTaskReceipt {
    pub source: ExtensionReceipt,
    pub task: ModelTask,
    pub input: Map<String, Value>,
    pub value: Map<String, Value>,
    pub model: String,
}

impl ModelTaskReceipt {
    /// A historical receipt stays valid independently of installed packages
    /// or runtime availability. Loading never executes the model task.
    pub fn check(&self) -> bool {
        self.source.check()
            && self.task.check().is_ok()
            && self.task.check_input(&self.input).is_ok()
            && self.task.check_output(&self.value).is_ok()
            && !self.model.trim().is_empty()
            && self.model.chars().count() <= 200
            && !self.model.chars().any(char::is_control)
    }
}
