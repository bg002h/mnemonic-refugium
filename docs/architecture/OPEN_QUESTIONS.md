# Open questions and documentation drift

Questions still open for Refugium, each checked against the default branches when this
file was last edited. They are handoffs, not requirements. Delete an item when it is
resolved; link the change that resolved it in the commit, not here.

| Item and owner | What is unresolved | Consequence |
| --- | --- | --- |
| API and CLI printed-text parity: API owner | The CLI sets process-wide statics while parsing (for example whether reruns name the tip) and a direct API call does not, so rerun advice such as a coin-mismatch address remedy may differ. Not reproduced at runtime | Add a focused CLI and API comparison before claiming byte parity |
| Device and offline integration: hardware and Sitting owners | Neither repository depends on `mnemonic-engrave`, although [its manifest](https://github.com/bg002h/mnemonic-engrave/tree/master/crates/me-cli) says a Refugium app links the library. Plans that propose device integration are not a runtime edge | Agree source revisions, host contracts and ownership before building the device path |
| Historical status text: documentation owners | The [API specification](../../design/SPEC_mr_codec_api.md) still opens as a draft against an old base, and early plans keep draft status although the work landed | Reconcile status headers when each lane closes; keep the normative decisions and review history |
