# Working on Provost

Start with README.md and RUNBOOK.md. Follow any additional project instructions in this checkout.

Consider [where judgment belongs](design-process.md#where-judgment-belongs). Before coding a decision into Provost, ask whether an agent could make it given the right information and tools.

- The Rust workspace is in kernel/. Use `cargo test --workspace --locked` there. In hud/ run `npm ci`, `npm run build` and then `npm test`. Some tests read the built pages.
- Keep the browser and terminal HUD in step. Use Google Chrome for browser checks. Commands, permissions and records live in the kernel. Put vendor-specific behavior in the runner adaptors.
- Use an isolated PROVOST_HOME and kernel/fixtures/fake-agent.sh for local trials. Starting a real home can resume paid work. Keep credentials, session files and customer data out of fixtures and commits.
- The launcher uses the existing release build. Rebuild with `cargo build --release --locked` in kernel/ after changing Rust.
