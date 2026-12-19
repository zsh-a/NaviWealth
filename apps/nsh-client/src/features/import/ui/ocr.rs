//! One local screenshot beside the three fields that affect posting and identity.
use super::*;
use crate::infrastructure::photos;
use navi_finance::{import::receipts::ocr::Source, money, repository::Error};

pub(super) fn review(
    draft: &Draft,
    source: &Source,
    open: impl Fn(Panel) + Copy + 'static,
) -> View {
    let reference = draft.parsed.rows[0].reference.clone().unwrap_or_default();
    let mut body = view().gap_2().child(detail_kit::fact(
        tr::copy("Transaction reference", "交易单号"),
        reference,
    ));
    if source.needs_review() {
        body = body.child(
            text(tr::copy(
                "Compare the flagged fields with the screenshot before saving.",
                "记账前，请对照截图核对标出的字段。",
            ))
            .typo(Type::Body)
            .text_color(color::caution()),
        );
    }
    body.child(
        Btn::tonal()
            .icon(Icon::Photo)
            .label(|| tr::copy("View and correct receipt", "查看原图并校对").into())
            .on_press(move || open(Panel::Ocr)),
    )
}

fn label(field: &'static str, flagged: bool) -> String {
    if flagged {
        format!("{field} · {}", tr::copy("Check", "请核对"))
    } else {
        field.into()
    }
}

fn original(name: String) -> View {
    if photos::folder().is_some_and(|dir| !dir.join(&name).is_file()) {
        return view().child(
            text(tr::copy(
                "This backup has no screenshot. Compare with the original payment in your wallet.",
                "此设备没有这张截图，请打开支付应用核对原交易。",
            ))
            .typo(Type::Body)
            .text_color(color::caution()),
        );
    }
    let source = photos::resource(move || Some(name.clone()), photos::MediaSize::Original);
    let enlarged = signal(false);
    view().child(
        nsh_base::button()
            .accessibility_label(move || {
                Some(
                    if enlarged.get() {
                        tr::copy("Shrink receipt", "缩小原图")
                    } else {
                        tr::copy("Enlarge receipt", "放大原图")
                    }
                    .into(),
                )
            })
            .on_press(move || enlarged.update(|large| *large = !*large))
            .child(
                image(move || source.get().unwrap_or_else(|| "".into()))
                    .test_id("receipt-original")
                    .w_full()
                    .h(move || {
                        if enlarged.get() {
                            px(window().height.0 * 0.8)
                        } else {
                            px(236.)
                        }
                    })
                    .object_fit(ResizeMode::Contain)
                    .accessibility_elements_hidden(true),
            ),
    )
}

pub(super) fn panel(panel: Signal<Option<Panel>>) -> (View, View) {
    let Some(draft) = data::current() else {
        return (view(), view());
    };
    let Some(source) = data::ocr_source(&draft) else {
        return (view(), view());
    };
    let row = &draft.parsed.rows[0];
    let amount = signal(money::format(-row.amount));
    let at = signal(row.at.strftime("%Y-%m-%d %H:%M:%S").to_string());
    let reference = signal(row.reference.clone().unwrap_or_default());
    let error = signal(None::<String>);
    let amount_label = tr::copy("Amount paid", "实付金额");
    let time_label = tr::copy("Payment time", "支付时间");
    let id_label = tr::copy("Transaction reference", "交易单号");
    let fields = view()
        .gap_3()
        .child(original(source.image))
        .child(field(
            label(amount_label, source.check_amount),
            crate::ui::field::number_input(amount, "CNY", amount_label),
        ))
        .child(field(
            label(time_label, source.check_time),
            text_input(at)
                .label(time_label)
                .placeholder("YYYY-MM-DD HH:MM:SS"),
        ))
        .child(field(
            label(id_label, source.check_reference),
            text_input(reference).label(id_label),
        ));
    let actions = view().gap_2()
        .child(when(move || error.get().is_some(), move || error_message(error)))
        .child(Btn::primary().label(|| tr::copy("Finish checking", "核对完成").into())
            .on_press(move || {
                let problem = match data::correct_ocr(
                    &draft,
                    &amount.get_untracked(),
                    &at.get_untracked(),
                    &reference.get_untracked(),
                ) {
                    Ok(()) => {
                        dismiss_keyboard();
                        panel.set(None);
                        return;
                    }
                    Err(Error::Invalid("invalid receipt amount")) => tr::copy(
                        "Enter a positive amount with at most two decimals.",
                        "请填写大于零的金额，最多两位小数。",
                    ),
                    Err(Error::Invalid("invalid receipt time")) => tr::copy(
                        "Use a valid date and time: YYYY-MM-DD HH:MM:SS.",
                        "请填写有效日期和时间，格式为 YYYY-MM-DD HH:MM:SS。",
                    ),
                    Err(Error::Invalid("invalid receipt reference")) => tr::copy(
                        "Check the transaction reference. Use 3–128 letters, digits, hyphens or underscores.",
                        "请核对交易单号，应为 3–128 位字母、数字、短横线或下划线。",
                    ),
                    Err(Error::Invalid("receipt already pending")) => tr::copy(
                        "That reference is already pending. Check the other receipt before changing it.",
                        "已有相同单号的待核对凭证，请先核对另一张凭证。",
                    ),
                    Err(Error::RecordChanged) => tr::stale(),
                    Err(_) => tr::failed(),
                };
                error.set(Some(problem.into()));
            }));
    (fields, actions)
}
