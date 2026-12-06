use super::Strings;

pub(crate) fn source_label(source: &str) -> &str {
    use super::catalog::copy;
    match source {
        "manual" => super::s().manual_source,
        "manual_retracted" => copy("Manual price withdrawn", "已撤销手动价格"),
        "base" => copy("Base currency", "本位币"),
        "cost" => copy("Cost", "成本"),
        "tencent" => super::catalog::market_price(),
        "tencent:raw" => copy("Tencent unadjusted close", "腾讯未复权收盘价"),
        "frankfurter:ecb" => copy("ECB", "欧洲央行"),
        "dated" | "" => copy("Unknown source", "来源未知"),
        other => other,
    }
}

impl Strings {
    pub fn net_change_since(&self, day: crate::domain::meal::Day, with_year: bool) -> String {
        let date = self.axis_date(day, with_year);
        if self.zh() {
            format!("较{date}")
        } else {
            format!("Since {date}")
        }
    }
}
