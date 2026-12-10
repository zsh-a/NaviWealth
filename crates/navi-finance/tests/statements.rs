//! Byte decoding belongs to the Rust host; signed TS fixtures cover row parsing.
use navi_finance::statement;

#[test]
fn representative_alipay_file_decodes_identically_in_utf8_and_gb18030() {
    let original = include_str!(
        "../../../extensions/statement-importers/tests/fixtures/alipay_representative.csv"
    );
    let (gbk, _, _) = encoding_rs::GB18030.encode(original);
    let utf8 = statement::decode(original.as_bytes()).unwrap();
    assert_eq!(statement::decode(&gbk).unwrap(), utf8);
    assert_eq!(utf8, original);
}
