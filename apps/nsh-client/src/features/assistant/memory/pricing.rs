//! A literal price in a confirmed memory can be used without a model.
//! Leave free-form instructions, ambiguous merchants and combined prices
//! to the normal conversation. A match offers a preview, never a write.
use super::{Day, MAIN_THREAD_ID, Memory, active, clock, memory_state, selected_thread};
use navi_finance::money;

#[derive(Debug, PartialEq, Clone)]
pub(crate) struct Price {
    pub minor: i64,
    pub grams: u16,
    pub revision: String,
}

pub(crate) fn for_meal(payee: &str, day: Day) -> Option<Price> {
    let topic = selected_thread().unwrap_or_else(|| MAIN_THREAD_ID.into());
    let today = clock::today();
    memory_state().with(|rows| {
        one_price(
            rows.0
                .iter()
                .filter(|m| active(m, &topic, today) && active(m, &topic, day)),
            payee,
        )
    })
}

fn one_price<'a>(memories: impl Iterator<Item = &'a Memory>, payee: &str) -> Option<Price> {
    let mut prices = memories.filter_map(|m| {
        let (minor, grams) = cny_price(&m.text, payee)?;
        Some(Price {
            minor,
            grams,
            revision: m.revision.clone(),
        })
    });
    let first = prices.next()?;
    prices.next().is_none().then_some(first)
}

fn cny_price(text: &str, payee: &str) -> Option<(i64, u16)> {
    if payee.trim().is_empty() {
        return None;
    }
    let price = text
        .trim()
        .strip_prefix(payee.trim())?
        .trim_start_matches([':', '：', ' '])
        .trim_end_matches('。')
        .replace([' ', '\u{3000}'], "")
        .replace(['g', 'G'], "克");
    let (grams, yuan) = if let Some(rate) = price.strip_prefix("CNY") {
        let (amount, g) = rate.split_once('/')?;
        (g.strip_suffix('克')?, amount)
    } else if let Some(rate) = price.strip_prefix('每') {
        let (g, amount) = rate.split_once('克')?;
        (g, amount.strip_suffix('元')?)
    } else {
        let (amount, g) = price.split_once("元/")?;
        (g.strip_suffix('克')?, amount)
    };
    let grams = grams
        .parse::<u16>()
        .ok()
        .filter(|g| (1..=1000).contains(g))?;
    let minor = money::parse(yuan, false).filter(|n| *n > 0)?;
    Some((minor, grams))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_a_literal_rate_for_this_merchant() {
        for text in ["公司食堂每 100 克 4 元", "公司食堂：4.00 元/100g。"] {
            assert_eq!(cny_price(text, "公司食堂"), Some((400, 100)));
        }
        for text in [
            "公司食堂二楼每100克4元",
            "公司食堂每100克4元，素菜2元",
            "公司食堂每0克4元",
            "公司食堂每100克4美元",
            "其他食堂每100克4元",
        ] {
            assert_eq!(cny_price(text, "公司食堂"), None);
        }
        let first:Memory=serde_json::from_value(serde_json::json!({"id":"a","revision":"v1","valid_from":"2000-01-01","updated_at_ms":1,"text":"公司食堂每100克4元"})).unwrap();
        let other = Memory {
            text: "公司食堂每100克3元".into(),
            ..first.clone()
        };
        assert!(one_price([&first, &other].into_iter(), "公司食堂").is_none());
    }
}
