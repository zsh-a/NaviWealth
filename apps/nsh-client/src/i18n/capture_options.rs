use super::s;
use crate::domain::recognition::Lang;

pub(crate) struct Copy {
    pub context: &'static str,
    pub context_note: &'static str,
}
pub(crate) fn copy() -> Copy {
    match s().lang {
        Lang::Zh => Copy {
            context: "参考最近记录和常吃餐食",
            context_note: "点发送时，允许当前模型参考近期餐食、收支、体重、所持证券和常吃餐食。仅供起草。",
        },
        Lang::En => Copy {
            context: "Use recent records and favorites",
            context_note: "On Send, let this model use recent meals, transactions, weight, held securities and favorite meals to draft records.",
        },
    }
}
