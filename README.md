# vat_refund

## Project Title
vat_refund

## Project Description
`vat_refund` is a Soroban smart contract that digitises the end-to-end Value Added Tax (VAT) refund workflow between businesses and a national tax authority. Today, claiming a VAT refund is a slow, paper-heavy process where invoices are mailed in, officers review them privately, and businesses wait weeks for a decision with little transparency. This dApp moves the entire claim lifecycle on-chain: a registered business submits a refund request with its invoice references, a whitelisted tax officer approves or rejects it, and every action becomes a tamper-proof, publicly auditable record on the Stellar ledger.

## Project Vision
Our vision is a borderless, transparent VAT regime in which any compliant business — from a freelance designer to a multinational exporter — can file a refund claim in seconds and watch it move through the authority's pipeline in real time. By anchoring claim IDs, approved amounts, and rejection reasons to Stellar's low-cost, high-throughput ledger, we want to eliminate the opacity and corruption surface of legacy tax portals while giving auditors and citizens a single source of truth they can verify themselves.

## Key Features
- **Business registration** — Each company registers once with its on-chain address and national `tax_id`; duplicate registrations are rejected.
- **Refund submission** — Registered businesses file claims bound to a tax period (e.g. `2026-Q1`), a requested amount, and a list of invoice reference strings.
- **Officer approval / rejection** — Only addresses whitelisted by the tax authority can approve (with a possibly reduced amount) or reject (with a written reason) a pending claim.
- **Authority governance** — The authority initialised at deploy time is the sole role that can add new tax officers, preventing privilege creep.
- **Status & analytics** — Public read functions expose per-claim status (`pending` / `approved` / `rejected`), the full claim record, total approved volume, and total claim count for off-chain dashboards.
- **Event stream** — `SUBMIT`, `APPROVE`, and `REJECT` events are emitted on every state change so indexers and notification bots can react in real time.

## Contract

- **Network:** Stellar Testnet (Public)
- **Scope:** finance dApp — see `contracts/vat_refund/src/lib.rs` for the full vat_refund business logic.
- **Functions exposed:** see `Key Features` above and the `pub fn` list in `lib.rs`.
- **Contract ID:** `CB6VLESGCO7KPDGQSLUDRUJ55QJPNURPP6NXTXWULSX7RUPKCZU6K3K7`
- **Explorer template:** `https://stellar.expert/explorer/testnet/tx/6f1d0867a95466ae15ea9a8fc4a08ff105d9531e98ca0035d59c4390b9b6fdfb`


## Future Scope
- **Native settlement** — Replace the bookkeeping-only `amount_approved` with an actual on-chain disbursement in USDC or a CBDC-style stablecoin issued by the tax authority, so approval and payout are atomic.
- **Invoice attestations** — Integrate cryptographic receipts (e.g. Merkle-rooted invoice hashes or zk-SNARKs) so officers can verify invoice validity without exposing commercial secrets on-chain.
- **Appeals & multi-officer review** — Add a second-tier appeal flow where rejected claims can be escalated and require an M-of-N officer signature to overturn.
- **Cross-border VAT clearing** — Allow multiple tax authorities to register as cooperating issuers so VAT refunds for exports can be netted directly between jurisdictions.
- **Front-end & mobile portal** — Ship a Freighter-connected web dApp and a mobile companion for businesses to file claims, upload invoice metadata, and receive push notifications on status changes.
- **Compliance analytics** — Open the event stream to public BI dashboards (Dune-style) showing refund turnaround times, rejection-reason frequencies, and per-period aggregate flows.

## Profile

- **Name:** <!-- Fill github name -->
- **Project:** `vat_refund` (finance)
- **Built with:** Soroban SDK 25, Rust, Stellar Testnet
