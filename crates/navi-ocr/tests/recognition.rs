use navi_ocr::{candidate_from_lines, recognize, recognize_lines};

const EXPECTED: &str = concat!(
    "微信支付\n交易类型：商户消费\n交易状态：支付成功\n",
    "支付时间：2026-12-08 12:10:03\n实付金额：¥38.50\n",
    "交易单号：example-001\n交易对方：示例餐厅\n支付方式：零钱"
);

#[test]
fn embedded_models_recognize_complete_receipt_and_decline_incomplete_receipt() {
    let scratch = tempfile::tempdir().unwrap();
    let candidate = recognize(
        include_bytes!("fixtures/receipt-wechat.png"),
        scratch.path(),
    );
    let candidate = candidate.unwrap();
    assert_eq!(candidate.text, EXPECTED);
    assert!(candidate.check_reference);

    // Assert inference itself worked rather than accepting any failure as a
    // safe fallback. The fixture deliberately omits the transaction reference.
    let lines = recognize_lines(
        include_bytes!("fixtures/receipt-incomplete.png"),
        scratch.path(),
    )
    .unwrap();
    assert!(!lines.is_empty());
    assert_eq!(candidate_from_lines(&lines), None);
    assert_eq!(recognize(b"not an image", scratch.path()), None);
    assert_eq!(scratch.path().read_dir().unwrap().count(), 0);
}
