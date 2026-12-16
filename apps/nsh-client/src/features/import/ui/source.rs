use super::*;
pub(super) fn open_error(failure: data::OpenFailure) -> &'static str {
    match failure {
        data::OpenFailure::Busy => tr::copy(
            "Resume or discard the current import first.",
            "请先继续核对或放弃当前导入。",
        ),
        data::OpenFailure::Unreadable => tr::unreadable(),
        data::OpenFailure::TooLarge => tr::copy(
            "The statement exceeds the reader's size limit. Choose a smaller export.",
            "账单超出解析器的大小限制，请选择较小的账单。",
        ),
        data::OpenFailure::ImporterUnavailable => tr::copy(
            "The built-in statement importer is unavailable. Enable it or restore it in Extensions, then choose the file again.",
            "内置账单导入器不可用。请在扩展中启用或恢复后重新选择文件。",
        ),
        data::OpenFailure::ReaderMismatch => tr::copy(
            "This file does not match the chosen statement reader. Choose the correct reader or use automatic detection.",
            "文件与所选账单解析器不匹配。请选择正确解析器或自动识别。",
        ),
        data::OpenFailure::ExtensionFailed => tr::copy(
            "The selected extension could not parse this file or is no longer allowed. Check its status and choose the file again.",
            "所选扩展无法解析此文件或授权已失效。请检查扩展状态后重新选择文件。",
        ),
        data::OpenFailure::Storage => tr::copy(
            "Could not keep the import draft. Try again.",
            "无法保留导入草稿，请重试。",
        ),
    }
}

pub(super) fn legacy_body(
    name: &str,
    busy: Signal<bool>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let recover = if data::canonical_available() {
        Btn::primary()
            .label(|| tr::copy("Reparse draft", "重新解析草稿").into())
            .busy(move || busy.get())
            .on_press(move || {
                if busy.get_untracked() { return; }
                busy.set(true);
                error.set(None);
                tasks::spawn_app(async move {
                    if destructive(
                        tr::copy("Reparse draft?", "重新解析草稿？"),
                        tr::copy("Unconfirmed mappings, row edits and selections will be reset only if parsing succeeds. Saved records and mappings are unchanged.", "重新解析成功后，会清除本次的账户关联、编辑和选择。已保存的交易和关联不变。"),
                        s().cancel,
                        tr::copy("Reparse", "重新解析"),
                    ).await && let Err(failure) = data::reparse_legacy().await {
                        error.try_set(Some(open_error(failure).into()));
                    }
                    busy.try_set(false);
                });
            }).into_element()
    } else {
        Btn::primary()
            .label(|| tr::copy("Manage extensions", "管理扩展").into())
            .on_press(|| nav::push(nav::Route::Extensions))
            .into_element()
    };
    view().gap_4()
        .child(empty_state(Icon::Receipt, || tr::copy("Retained statement draft", "保留的账单草稿").into())
            .body(|| tr::copy("This draft uses the retired statement reader. Review it again with the current importer before confirming any transactions.", "此草稿使用旧账单解析器。请用当前导入器重新核对后再确认交易。").into()))
        .child(text(name.to_owned()).typo(Type::Subhead).text_color(color::body()))
        .child(recover)
        .child(Btn::ghost()
            .label(|| tr::copy("Discard draft", "放弃草稿").into())
            .disabled(move || busy.get())
            .on_press(move || {
                tasks::spawn_app(async move {
                    if destructive(
                        tr::copy("Discard import?", "放弃导入？"),
                        tr::copy("The retained file and its unconfirmed edits will be removed. Saved records are unchanged.", "保留的文件及未确认的修改将被删除，已保存的记录不受影响。"),
                        s().cancel,
                        tr::copy("Discard", "放弃"),
                    ).await {
                        fail(error, data::discard());
                    }
                });
            }))
}

pub(super) fn entry_body(
    pick: impl Fn(data::Reader) + Copy + 'static,
    busy: Signal<bool>,
    review_receipts: impl Fn() + Copy + 'static,
    readers_open: Signal<bool>,
) -> impl IntoElement {
    let readers = data::readers();
    let automatic = readers.contains(&data::Reader::Automatic);
    let available = !readers.is_empty();
    let mut list = view();
    for (idx, reader) in readers
        .into_iter()
        .filter(|reader| *reader != data::Reader::Automatic)
        .enumerate()
    {
        let formats = reader
            .suffixes()
            .iter()
            .map(|suffix| suffix.to_ascii_uppercase())
            .collect::<Vec<_>>()
            .join(" · ");
        let (name, description, glyph): (String, String, Icon) = match &reader {
            data::Reader::Automatic => unreachable!("automatic action is above the reader list"),
            data::Reader::Alipay => (
                tr::copy("Alipay statement", "支付宝账单").into(),
                formats,
                Icon::Wallet,
            ),
            data::Reader::Wechat => (
                tr::copy("WeChat Pay statement", "微信支付账单").into(),
                formats,
                Icon::Conversation,
            ),
            data::Reader::Ccb => (
                tr::copy("CCB debit card statement", "建行储蓄卡账单").into(),
                formats,
                Icon::CreditCard,
            ),
            data::Reader::Cmb => (
                tr::copy("CMB credit card statement", "招行信用卡账单").into(),
                formats,
                Icon::CreditCard,
            ),
            data::Reader::Extension { name, version, .. } => (
                name.clone(),
                format!(
                    "{} · {version} · {formats}",
                    tr::copy("Extension parser", "扩展解析器")
                ),
                Icon::Receipt,
            ),
        };
        let label = format!("{} {name}", tr::copy("Choose", "选择"));
        if idx > 0 {
            list = list.child(hairline(0.0));
        }
        list = list.child(
            row_button(move || pick(reader.clone()))
                .accessibility_label(Some(label.into()))
                .disabled(move || busy.get())
                .min_h(px(60.0))
                .gap_3()
                .py_2()
                .child(icon(glyph, 20.0, color::muted()))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(text(name).typo(Type::Headline).text_color(color::ink()))
                        .child(
                            text(description)
                                .typo(Type::Caption)
                                .text_color(color::muted()),
                        ),
                )
                .child(icon(Icon::ChevronRight, 14.0, color::faint())),
        );
    }
    let source = if automatic {
        view()
            .gap_4()
            .pt_2()
            .child(
                text(tr::formats())
                    .typo(Type::Body)
                    .text_color(color::body()),
            )
            .child(
                Btn::primary()
                    .icon(Icon::Archive)
                    .label(|| tr::pick().into())
                    .busy(move || busy.get())
                    .on_press(move || pick(data::Reader::Automatic)),
            )
            .child(crate::ui::surface::reveal(
                readers_open,
                list,
                crate::ui::surface::disclosure(readers_open, || {
                    tr::copy("Choose a statement reader", "手动选择账单来源").into()
                })
                .test_id("choose-reader"),
            ))
            .into_element()
    } else if available {
        list.into_element()
    } else {
        empty_state(Icon::Receipt, || {
            tr::copy("Reader unavailable", "账单导入器不可用").into()
        })
        .body(|| open_error(data::OpenFailure::ImporterUnavailable).into())
        .action(
            Btn::primary()
                .label(|| tr::copy("Manage extensions", "管理扩展").into())
                .on_press(|| nav::push(nav::Route::Extensions)),
        )
        .into_element()
    };
    view().gap_4()
        .child(when(|| data::receipt_count() > 0, move || {
            row_button(review_receipts)
                .test_id("review-payment-receipts")
                .disabled(move || busy.get())
                .min_h(px(60.0))
                .gap_3()
                .child(icon(Icon::Receipt, 20.0, color::muted()))
                .child(view().flex_1().gap_1()
                    .child(text(|| format!("{} {}", data::receipt_count(), tr::copy("pending payments", "张凭证待核对"))).typo(Type::Headline).text_color(color::ink()))
                    .child(text(tr::copy("Review saved receipts", "核对已保留回执")).typo(Type::Caption).text_color(color::muted())))
                .child(icon(Icon::ChevronRight, 14.0, color::faint()))
        }))
        .child(source)
        .child(text(tr::copy(
            "Files stay on this device and are never sent to a model. Extensions only receive files you select for them.",
            "文件在本机处理，不发给模型。扩展只读所选文件。",
        )).typo(Type::Caption).text_color(color::muted()))
}
