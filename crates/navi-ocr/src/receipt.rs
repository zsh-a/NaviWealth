use std::collections::HashSet;

use crate::Line;

const FIELDS: [&str; 8] = [
    "交易类型",
    "交易状态",
    "支付时间",
    "实付金额",
    "交易单号",
    "交易订单号",
    "交易对方",
    "支付方式",
];
const THRESHOLD: f32 = 0.92;
// A line score averages many characters. One wrong digit can still clear
// the acceptance gate. Use the stricter band as a hint, not a probability.
const REVIEW_BELOW: f32 = 0.98;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,
    pub check_amount: bool,
    pub check_time: bool,
    pub check_reference: bool,
}

/// Normalizes a complete, high-confidence receipt without guessing any field.
/// The host's signed statement parser still owns semantic validation.
pub fn candidate_from_lines(lines: &[Line]) -> Option<Candidate> {
    if !(6..=32).contains(&lines.len())
        || lines
            .iter()
            .any(|line| !(THRESHOLD..=1.0).contains(&line.confidence))
    {
        return None;
    }
    let mut text = lines
        .iter()
        .map(|line| (trim(&line.text), line.confidence))
        .filter(|(s, _)| !s.is_empty());
    let (heading, _) = text.next()?;
    let reference = match heading {
        "微信支付" => "交易单号",
        "支付宝" => "交易订单号",
        _ => return None,
    };
    let mut result = Candidate {
        text: String::from(heading),
        check_amount: false,
        check_time: false,
        check_reference: false,
    };
    let mut seen = HashSet::new();
    while let Some((line, mut confidence)) = text.next() {
        let (key, raw_value) = field_line(line).unwrap_or((line, ""));
        let key = trim(key);
        if !FIELDS.contains(&key) || !seen.insert(key) {
            return None;
        }
        let mut value = trim(raw_value);
        if value.is_empty() {
            let (next, score) = text.next()?;
            value = next;
            confidence = confidence.min(score);
        }
        if value.is_empty()
            || value.encode_utf16().count() > 256
            || value.chars().any(char::is_control)
            || FIELDS.contains(&value)
            || field_line(value).is_some_and(|(key, _)| FIELDS.contains(&key))
        {
            return None;
        }
        let uncertain = confidence < REVIEW_BELOW;
        match key {
            "实付金额" => result.check_amount = uncertain,
            "支付时间" => result.check_time = uncertain,
            // Exact references are case sensitive. OCR commonly confuses
            // letters and digits even when the entire line scores highly.
            "交易单号" | "交易订单号" => {
                result.check_reference |=
                    uncertain || value.contains(|c: char| c.is_ascii_alphabetic());
            }
            _ => {}
        }
        result.text.push('\n');
        result.text.push_str(key);
        result.text.push('：');
        result.text.push_str(value);
    }
    ["交易类型", "交易状态", "支付时间", "实付金额", reference]
        .into_iter()
        .all(|field| seen.contains(field))
        .then_some(result)
        .filter(|result| result.text.encode_utf16().count() < 4000)
}

// The previous Android gate uses Kotlin Char.isWhitespace(), which includes
// ASCII information separators but not U+0085 (NEL).
fn trim(value: &str) -> &str {
    value.trim_matches(|c: char| {
        (c.is_whitespace() && c != '\u{0085}') || matches!(c, '\u{001c}'..='\u{001f}')
    })
}

// Equivalent to the previous JVM regex ^([^:：]+)[:：]\s*(.*)$. The default
// Java regex uses ASCII \s; dot does not match line terminators.
fn field_line(value: &str) -> Option<(&str, &str)> {
    let (key, suffix) = value.split_once([':', '：'])?;
    let suffix = suffix.trim_start_matches([' ', '\t', '\n', '\u{000b}', '\u{000c}', '\r']);
    (!key.is_empty() && !suffix.contains(['\n', '\r', '\u{0085}', '\u{2028}', '\u{2029}']))
        .then_some((key, suffix))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECEIPT: [&str; 10] = [
        "微信支付",
        "交易类型：商户消费",
        "交易状态：支付成功",
        "支付时间",
        "2026-12-08 12:10:03",
        "实付金额",
        "¥38.50",
        "交易单号：example-001",
        "交易对方：示例餐厅",
        "支付方式：零钱",
    ];
    const EXPECTED: &str = concat!(
        "微信支付\n交易类型：商户消费\n交易状态：支付成功\n",
        "支付时间：2026-12-08 12:10:03\n实付金额：¥38.50\n",
        "交易单号：example-001\n交易对方：示例餐厅\n支付方式：零钱"
    );

    fn receipt() -> Vec<Line> {
        RECEIPT
            .iter()
            .map(|text| Line {
                text: (*text).into(),
                confidence: 0.99,
            })
            .collect()
    }

    #[test]
    fn normalizes_original_split_labels_without_guessing() {
        let mut lines = receipt();
        assert_eq!(candidate_from_lines(&lines).unwrap().text, EXPECTED);
        lines[0].text = " 支付宝\u{001c}".into();
        lines[7].text = "交易订单号:example-001".into();
        lines[6].confidence = THRESHOLD;
        let alipay = EXPECTED
            .replace("微信支付", "支付宝")
            .replace("交易单号", "交易订单号");
        assert_eq!(candidate_from_lines(&lines).unwrap().text, alipay);
    }

    #[test]
    fn flags_critical_fields_without_rewriting_accepted_text() {
        let mut lines = receipt();
        let candidate = candidate_from_lines(&lines).unwrap();
        assert!(!candidate.check_amount && !candidate.check_time);
        assert!(candidate.check_reference);
        lines[7].text = "交易单号：123456".into();
        lines[6].confidence = 0.97015;
        lines[3].confidence = 0.95;
        let candidate = candidate_from_lines(&lines).unwrap();
        assert!(candidate.check_amount && candidate.check_time);
        assert!(!candidate.check_reference);
        assert_eq!(candidate.text, EXPECTED.replace("example-001", "123456"));
        lines[7].confidence = 0.96;
        assert!(candidate_from_lines(&lines).unwrap().check_reference);
    }

    #[test]
    fn rejects_missing_duplicate_or_unexpected_fields() {
        let mut lines = receipt();
        lines.remove(7);
        assert_eq!(candidate_from_lines(&lines), None);

        let mut lines = receipt();
        lines.push(Line {
            text: "实付金额：¥12.00".into(),
            confidence: 0.99,
        });
        assert_eq!(candidate_from_lines(&lines), None);
        lines.last_mut().unwrap().text = "其他文字".into();
        assert_eq!(candidate_from_lines(&lines), None);

        let mut lines = receipt();
        lines[6].text = "交易单号：example-009".into();
        assert_eq!(candidate_from_lines(&lines), None);
        lines[6].text = "交易状态".into();
        assert_eq!(candidate_from_lines(&lines), None);
    }

    #[test]
    fn rejects_all_low_or_nonfinite_confidence_including_empty_lines() {
        for score in [0.919_999, 1.001, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut lines = receipt();
            lines[6].confidence = score;
            assert_eq!(candidate_from_lines(&lines), None);
        }
        let mut lines = receipt();
        lines.push(Line {
            text: " ".into(),
            confidence: 0.5,
        });
        assert_eq!(candidate_from_lines(&lines), None);
        lines.last_mut().unwrap().confidence = 0.99;
        assert_eq!(candidate_from_lines(&lines).unwrap().text, EXPECTED);
        assert_eq!(candidate_from_lines(&lines[..5]), None);
        while lines.len() <= 32 {
            lines.push(lines.last().unwrap().clone());
        }
        assert_eq!(candidate_from_lines(&lines), None);
    }

    #[test]
    fn retains_utf16_bounds_and_iso_control_rejection() {
        let mut lines = receipt();
        lines[8].text = format!("交易对方：{}", "😀".repeat(128));
        assert!(candidate_from_lines(&lines).is_some());
        lines[8].text = format!("交易对方：{}", "😀".repeat(129));
        assert_eq!(candidate_from_lines(&lines), None);
        lines[8].text = "交易对方：示\u{0085}例".into();
        assert_eq!(candidate_from_lines(&lines), None);
        lines[8].text = "交易对方：示\u{0001}例".into();
        assert_eq!(candidate_from_lines(&lines), None);
    }
}
