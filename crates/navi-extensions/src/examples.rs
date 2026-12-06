//! Built-in extensions consume the same generated installers as file import.

/// 订阅追踪: recurring charges, Today suggestions and the import hook.
pub const SUBSCRIPTIONS: &[u8] = include_bytes!("../examples/subs.nwx");

/// General events: manifest-only record kinds, quick logging and review.
pub const GENERAL_EVENTS: &[u8] = include_bytes!("../examples/events.nwx");

pub const BUILT_INS: [&[u8]; 2] = [SUBSCRIPTIONS, GENERAL_EVENTS];

#[cfg(test)]
mod tests {
    #[test]
    fn generated_installers_match_the_package_contract() {
        for bytes in [
            super::SUBSCRIPTIONS,
            super::GENERAL_EVENTS,
            include_bytes!("../examples/caffeine.nwx"),
            include_bytes!("../examples/ccb-import.nwx"),
            include_bytes!("../examples/typed-charts.nwx"),
            include_bytes!("../examples/merchant-rules.nwx"),
            include_bytes!("../examples/scoped-analysis.nwx"),
            include_bytes!("../examples/supplement-tracker.nwx"),
        ] {
            crate::Package::parse(bytes).unwrap();
        }
    }

    #[cfg(feature = "runtime")]
    #[test]
    fn generated_ui_and_enricher_examples_run_in_the_real_sandbox() {
        let host = crate::Host::start(crate::Limits::default());
        for bytes in [
            include_bytes!("../examples/typed-charts.nwx").as_slice(),
            include_bytes!("../examples/merchant-rules.nwx").as_slice(),
            include_bytes!("../examples/scoped-analysis.nwx").as_slice(),
            include_bytes!("../examples/supplement-tracker.nwx").as_slice(),
        ] {
            let package = crate::Package::parse(bytes).unwrap();
            host.check(package).wait().unwrap().unwrap();
        }
    }
}
