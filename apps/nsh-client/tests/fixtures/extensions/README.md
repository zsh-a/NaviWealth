# Extension contract probes

These small package envelopes are installed only by tests, through the same
review and runtime as a user package. They are not source packages or generated
installers. Each probe exercises one host boundary (file selection, model and
source tasks, foreground receipts, scoped object reads or statement enrichment).
Keep the scripts small and the expected contract data independent of the script.

The maintained feature sources and installers live under `extensions/` and
`crates/navi-extensions/examples/` respectively.
