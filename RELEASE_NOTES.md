**Release Notes**

**v0.5.0 - 2026-12-06**

- Post-quantum signatures: node identities, governance approvals, swarm
  messages and the validator registry accept hybrid Ed25519 + ML-DSA-87
  (FIPS 204) identities and signatures. `PH_SIGNING_ALGORITHM=hybrid` signs
  with both; `PH_SIGNATURE_POLICY=hybrid` refuses Ed25519-only signatures,
  including a hybrid signature with its ML-DSA-87 half removed. Existing
  Ed25519 identities and records keep verifying under the default policy.
- Post-quantum transport: `/power-house/noise-mlkem1024/1.0.0` adds an
  ML-KEM-1024 (FIPS 203) key exchange inside the Noise channel and seals all
  later traffic with AES-256-GCM keys derived by HKDF-SHA-384, so recorded
  sessions stay confidential unless both X25519 and ML-KEM-1024 are broken.
  It is offered before plain Noise; `PH_TRANSPORT_POLICY=ml-kem-1024` refuses
  the fallback.
- ML-DSA-87 native transactions (type 0x51) beside secp256k1 EVM
  transactions, with domain-separated account addresses.
  `PH_ACCOUNT_SIGNATURE_POLICY=ml-dsa-87` refuses secp256k1 transactions at
  admission; finalized blocks keep replaying.
- `SfcsRisc0ReceiptPolicy { stark_only }` and `--stark-only` on
  `julian verify-risc0-pha` / `verify-risc0-capsule` accept only hash-based
  STARK receipts and reject Groth16 (BN254) before verification.
- Optional succinct SFCS execution receipts
  (`julian sfcs risc0-prove --receipt-kind succinct`); composite receipts
  remain the default and both bind the same guest and journal.
- SFCS moved to the patched RISC Zero verifier roots (SDK 3.1.0, circuits
  4.1.0, GHSA-g6qg-9j8p-7j87). Receipts made with earlier verifier roots must
  be regenerated.
- Untrusted capsule and admission-artifact readers bound acquisition before
  allocation and reject oversized, non-regular or deeply nested inputs.
- Three-repetition sparse certificates (`PHSRv1` / `PHCRv1`); the existing
  sparse formats are unchanged. `docs/cryptographic_scope.md` lists which
  mechanisms are cryptographic and the migration state of each.
- API changes: governance and registry types carry `PublicIdentity` instead of
  an Ed25519 `VerifyingKey`; `decode_public_key_base64` returns the Ed25519
  component of a hybrid identity. PHA and Rootprint identities are unchanged.
- Network evidence is unchanged from v0.4.1: the RPC benchmark and wallet
  observations under `benchmarks/v0.4.1/` remain bound to retired chain
  177155, and the current network metadata still identifies chain 2026092601.

**v0.4.1 - 2026-10-18**

- Added an immutable `VerifiedRootprint` view that binds a checked graph to its
  canonical replay state. Memory Capsule and Observatory checks can reuse it
  without unchecked fingerprints, stale caches, or repeated artifact hashing.
- Removed duplicate artifact verification within Rootprint validation and
  unnecessary parent-artifact clones when creating branches.
- Reject exhausted branch sequence numbers before mutation instead of
  inserting branches with invalid parent ordering.
- Branch equivalence verifies graph integrity before comparing fingerprints
  in both Rust and Python. The Python SDK enforces the same unsigned 64-bit
  sequence bounds and rejects overflow before insertion.
- Extended the RPC publication gate with expected-genesis binding, bounded
  responses, strict response IDs, and optional wallet account/fee/sync checks.
- Updated compatible dependencies with published security fixes and moved the
  optional HTTP client to reqwest 0.12, removing the old rustls 0.21 dependency.
- Reject compressed guest ELF sections and loadable memory above 64 MiB before
  invoking the pinned RISC Zero loader. Canonical uncompressed guest identity
  is unchanged. Remaining upstream dependency advisories and their scope are
  recorded in `benchmarks/v0.4.1/dependency-audit-scope.json`; these changes do
  not establish a clean all-dependency audit.
- Updated current network metadata to chain 2026092601 and the `/2026/` routes.
  Prior benchmark evidence remains explicitly bound to retired chain 177155.
  The running validator is the separately released `20261008.3` runtime.
- Marked bundled chain-177155 interfaces as historical and disabled retired
  registration and telemetry requests; current wallet setup is linked directly.
- Updated fixed-size polynomial iteration and atomic peer accounting for current
  Clippy while retaining compatibility with the pinned Rust 1.93.1 proof host.
  The peer counter retains its saturating atomic update under contention.
- Pinned the container builder to Rust 1.93.1 and added image-build and CLI checks
  before release. Operator guides distinguish retained local-development tools
  from the separate current validator deployment.
- Added graph reuse, mutation rejection, overflow, RPC boundary tests and a
  reproducible Observatory verification benchmark. Core identity formats remain
  unchanged; semantic packets remain outside proof validity.

## v0.4.0 - 2026-07-28

### Whole-Program Private SFCS
- Added the opt-in `sfcs-risc0` backend for real whole-program private RISC-V
  execution proofs using RISC Zero 3.0.6 with development mode disabled.
- Added deterministic binding for the exact image ID, complete program binary,
  SFCS program graph, public journal, and successful receipt claim.
- Kept randomized proof transport outside `.pha` `phx_fingerprint` while
  requiring and cryptographically verifying its integrity-bound external
  attachment in the protocol-specific verifier.
- Added protocol-specific `.pha` and Memory Capsule verification, including
  fake-receipt, wrong-program, missing-attachment, statement-mutation, and
  receipt-mutation rejection.
- Added the `julian sfcs risc0-prove`, `verify-risc0-pha`, and
  `verify-risc0-capsule` commands with Rootprint, Memory Capsule,
  SLBIT-compatible semantic packet, Observatory sidecar, and report output.
- Added a pinned RISC Zero guest workspace and binary conformance fixture. CI
  rebuilds the guest and compares its RISC Zero image ID and deterministic
  SFCS graph identity inside a digest-pinned RISC Zero guest-builder container
  before generating real library and CLI proofs.
- Corrected the security description of the older `sfcs-zk` private-VM draft:
  it provides scoped relation proofs but is not the authoritative coherent
  whole-trace proof boundary.

### Transactional Verified Origin
- Added `Origin::manifest`, `Origin::derive`, and `Origin::verify` behind the
  `sfcs` feature.
- Made construction and derivation prepare-verify-commit transitions: graph,
  execution, synthesis, `.pha`, Rootprint, receipt, and creative-capacity
  invariants all pass before a candidate becomes observable.
- Added deterministic identity-bound creative-capacity accounting, complete
  rollback on failed derivation, mutation rejection, and a live executable
  demonstration.

### Security And Release Operations
- Retired the legacy deterministic Groth16 rollup envelope. ZK rollup
  settlement now fails closed until a pinned independent verifier key and
  proof boundary are implemented; optimistic settlement is unchanged.
- Added all-target SFCS tests to CI and a dedicated RISC Zero proof job.
- Updated active documentation, SDK metadata, containers, network metadata,
  release labels, and the Orbital Observatory for v0.4.0.

## v0.3.24 - 2026-07-01

### SFCS Public Documentation Correction
- Rewrote the README SFCS introduction to describe the implemented
  source-to-fractal, RV32I VM, public constraint proof, private proof profile,
  Rootprint, Memory Capsule, and semantic observability surface directly.
- Replaced `docs/sfcs_zkvm.md` with an implementation reference for the shipped
  SFCS private VM, compiler, provenance, and observability commands.
- Removed public-facing SFCS gate/unfinished positioning from active SFCS docs
  and website copy.
- Updated active documentation, SDK metadata, Docker labels, network metadata,
  release badges, and website release labels for `v0.3.24`.

## v0.3.23 - 2026-07-01

### Static README Version Badges
- Replaced the dynamic crates.io and docs.rs README badges with static
  `v0.3.23` badges so GitHub, crates.io, and docs.rs renderers cannot show
  stale cached badge versions from Shields.
- Updated active documentation, SDK metadata, network metadata, Docker labels,
  and website release labels for `v0.3.23`.

## v0.3.22 - 2026-07-01

### README Badge Cache Fix
- Updated the crates.io README badge URL with a cache-busting Shields query so
  GitHub and crates.io do not render the stale cached `v0.3.20` badge while
  the crate, docs.rs, and source README are already on the current release.
- Updated active documentation, SDK metadata, network metadata, Docker labels,
  and website release labels for `v0.3.22`.

## v0.3.21 - 2026-07-01

### SFCS Private VM Proof Memory Pipeline
- Extended `julian sfcs zk-private-vm` so the supported private RV32I VM
  profile now emits and verifies the complete proof-memory bundle: `.pha`,
  Rootprint, slbit-style semantic packet, Observatory sidecar, Memory Capsule,
  and machine-readable report.
- Added private VM semantic packet generation with explicit truth-boundary
  metadata: semantic packet data explains verified core state but cannot alter
  `.pha` or Rootprint proof identity.
- Added CLI end-to-end coverage proving `zk-private-vm` output verifies through
  both `julian sfcs verify-zk-pha` and `julian memory verify`.
- Updated SFCS and README positioning to remove confusing incomplete-claim
  wording while preserving the audited release gates for broader
  Rust/LLVM/binary-WASM compiler expansion.
- Updated active documentation, Python SDK metadata, Docker labels, network
  metadata, and website release labels for `v0.3.21`.

## v0.3.20 - 2026-07-01

### SFCS Private VM Proof Coverage
- Added finite-relation private bitwise proofs for `and`, `or`, `xor`,
  `andi`, `ori`, and `xori`, tied to the same bit commitments used by the
  private VM range layer.
- Added signed and unsigned private comparison proofs for `slt`, `sltu`,
  `slti`, and `sltiu`.
- Added non-equality and order branch proofs for `beq`, `bne`, `blt`, `bge`,
  `bltu`, and `bgeu`, while retaining equality proofs for the equality branch
  cases.
- Added byte-level private memory semantics for partial-width RV32I loads and
  stores, including low-byte store extraction, byte read-after-write
  consistency, and `lb`/`lh` sign-extension versus `lbu`/`lhu` zero-extension.
- Added CLI/report counters for `zk_memory_byte_proofs`,
  `zk_bitwise_proofs`, and `zk_comparison_proofs`, with mutation tests for all
  new proof families.

## v0.3.19 - 2026-06-30

### SFCS Private Proof Pipeline
- Added the opt-in `sfcs-zk` feature with the first privacy-preserving SFCS
  proof profile: a private no-overflow RV32I `add; ecall` relation using
  Pedersen commitments and a Fiat-Shamir Schnorr proof.
- Added `SfcsVmConstraintProof` under the base `sfcs` feature for transparent
  public VM transition, memory consistency, range coverage, trace digest, and
  execution-fractal proof binding.
- Added `julian sfcs vm-constraints` and
  `julian sfcs verify-vm-constraints-pha` for `.pha`-embedded public VM
  constraint proofs.
- Added `compile_public_rust_source(...)` and `julian sfcs rust-public`, a
  broader public Rust-subset source-to-fractal compiler for multi-parameter
  `u32` expression functions.
- Added `compile_llvm_ir_source(...)` and `julian sfcs llvm-ir`, a
  deterministic LLVM-style SSA i32 subset compiler for arithmetic, bitwise
  operations, unsigned comparisons, `select`, constants, and explicit returns.
- Added `compile_wasm_stack_source(...)` and `julian sfcs wasm-stack`, a
  deterministic WASM-style i32 stack IR source-to-fractal compiler.
- Added `compile_private_add_source(...)`, a constrained Rust-subset frontend
  for `pub fn add(lhs: u32, rhs: u32) -> u32 { lhs + rhs }`, emitting the
  deterministic private-add VM profile and a slbit-style semantic packet.
- Added `SfcsZkPrivateVmProof` and `julian sfcs zk-private-vm`, a general
  private VM proof profile for supported RV32I executions that keeps private
  inputs and trace data out of `.pha` while binding public outputs, digest
  commitments, and transition/memory/range coverage counters.
- Added verifier-side homomorphic private VM transition proofs for
  no-overflow/no-underflow linear relations (`add`, `addi`, `sub`, `subi`) and
  public-scale relations such as no-overflow `slli`.
- Added zero-knowledge 32-bit range proofs for committed private VM values used
  by those private transition relations, using bit commitments, Fiat-Shamir OR
  proofs for bitness, and homomorphic recomposition back to the original value
  commitment.
- Added zero-knowledge read-after-write memory consistency proofs for private
  VM memory events, proving hidden read addresses and values match prior hidden
  writes without revealing the addresses or values.
- Added private memory access transition binding: `lw/sw` address calculation
  can now be covered by the linear proof layer, while memory access values are
  equality-bound to the register values that produce stores or consume loads.
- Added zero-knowledge equality-branch proofs for covered private branch cases:
  `beq` taken and `bne` not taken now prove hidden branch operands are equal
  without exposing those operands.
- Added `julian sfcs rust-private-add`, which runs the constrained source
  through compile -> prove -> `.pha` -> Rootprint -> Observatory sidecar ->
  Memory Capsule and verifies the capsule before reporting success.
- Added mutation, compiler, and CLI coverage proving private witness data is
  not embedded in the proof artifact and semantic packets remain non-core.

### SFCS Dense Memory Execution
- Expanded the opt-in SFCS source-to-fractal frontend with deterministic
  division, remainder, comparisons, bitwise integer operations, shifts, and
  ordered `load(...)` / `store(...)` memory operations.
- Added per-step deterministic memory digests to `SfcsExecutionTrace`, binding
  memory state before and after every executed node into the replayable trace.
- Kept arithmetic fast-path extraction separate from dense/control/memory
  boundaries so synthesis plans preserve the Sovereign Fast Path without
  mutating Rootprint v1 or `.pha` fingerprint rules.
- Added deterministic execution rejection for division by zero, remainder by
  zero, and invalid shift amounts.

### JULIAN SFCS CLI
- Added feature-gated `julian sfcs source`, `eval`, `inspect`, and
  `verify-pha` commands for offline parsing, replay, report generation, `.pha`
  embedding, and SFCS embedding verification.
- Added CLI integration coverage proving a dense-memory SFCS source file can
  be parsed, executed, embedded into `.pha`, and verified from the binary.

### Conformance
- Extended SFCS tests to cover dense integer operations, ordered memory
  mutation digests, `.pha` execution embedding replay, synthesis dense-boundary
  classification, invalid execution rejection, and the new CLI workflow.

## v0.3.18 - 2026-06-30

### SFCS Native Expression Frontend
- Added `SfcsGraph::from_source(...)`, a higher-level source-to-fractal
  frontend that accepts `input`, `let`, and `output` statements and lowers
  expressions directly into committed SFCS graph nodes.
- Added deterministic expression support for integer constants, identifiers,
  `+`, `-`, `*`, `==`, `&&`, `||`, `!`, parentheses, and
  `if <expr> then <expr> else <expr>`.
- Added the `alias` SFCS operation so repeated source values such as `a + a`
  and direct assignments such as `let x = a` become explicit committed graph
  structure without weakening duplicate-input validation.
- Added execution-embedding tests proving expression-fronted graphs replay
  through `.pha`, regenerate synthesis metadata, and reject malformed or
  unknown source.

## v0.3.17 - 2026-06-30

### SFCS Connected Region Discovery
- Clarified the SFCS development contract: the objective is direct
  source-to-fractal execution that makes external circuit compilers and zkVM
  workflows unnecessary and unwise as the default path for targeted Power
  House workloads.
- Added committed SFCS node metadata and direct source directives for labels
  and deterministic metadata without changing `.pha`, Rootprint, Memory
  Capsule, or slbit rules.
- Added direct source parsing and deterministic execution for `sub`, `eq`,
  `and`, `or`, and `not`, expanding the executable fractal representation for
  control-oriented source logic.
- Added deterministic connected structure regions with stable region IDs,
  entry nodes, output nodes, and domain-separated region digests.
- Bound synthesis operations to the exact structure-region digest that produced
  them so fast-path extraction and dense boundaries are replayable sub-fractal
  data rather than flat node counters.
- Extended SFCS `.pha` execution verification to reject stale public region
  counters while preserving existing core fingerprint and Rootprint v1
  compatibility.

## v0.3.16 - 2026-06-30

### Executable SFCS Draft
- Added direct SFCS source parsing through `SfcsGraph::from_program(...)` so
  source text maps into computational-fractal nodes without a circuit compiler
  stage.
- Added deterministic execution traces for the arithmetic subset, including
  input digests, output digests, per-step digests, and full trace digests.
- Added deterministic synthesis plans that record fast-path extraction regions,
  dense/general boundaries, operation digests, and an embedding invariant
  digest.
- Added `SfcsGraph::to_execution_pha_artifact(...)` plus
  `verify_sfcs_execution_embedding(...)` to replay graph, trace, synthesis
  plan, public outputs, and provenance digests from ordinary `.pha` core data.
- Expanded SFCS adversarial tests to cover parser failures, trace mutation,
  synthesis determinism, execution artifact replay, and output tampering.

## v0.3.15 - 2026-06-30

### Docs.rs API Link Fix
- Promoted `verify_sfcs_pha_embedding` from a root re-export alias to a real
  documented root function so docs.rs and README API links resolve directly.
- Kept the underlying SFCS `.pha` embedding verifier unchanged.

## v0.3.14 - 2026-06-30

### SFCS Draft Gate
- Added the opt-in `sfcs` feature with draft computational-fractal graph
  primitives, deterministic graph digestion, deterministic structure discovery,
  an arithmetic subset evaluator, and a `SovereignFastPath` interface.
- Added explicit SFCS `.pha` embedding verification so a core-valid `.pha` can
  still be rejected if its fractal digest, public counters, or payload binding
  are inconsistent.
- Kept SFCS outside the default feature set and preserved Rootprint v1 branch
  identity, `.pha` fingerprint rules, Memory Capsule verification order, and
  slbit separation.

### Observatory Upgrade
- Added an SFCS browser verification path to `mfenx.com` that checks graph
  shape, structure discovery, fractal digest, `.pha` projection, branch ID, and
  replay fingerprint boundary locally.
- Expanded the public Observatory to six verification paths and added an SFCS
  truth-boundary readout without changing network or core proof behavior.

### Conformance
- Added adversarial SFCS tests for duplicate keys, float rejection, duplicate
  graph edges, duplicate outputs, cycle rejection, stale digest metadata, public
  counter mismatch, deterministic round trips, and `.pha`/Rootprint/Memory
  Capsule isolation.

## v0.3.13 - 2026-06-27

### Verifiable Memory Foundation
- Added Memory Capsule v1 (`.phm`) as a portable proof-memory container for
  `.pha` core artifacts, Rootprint lineage, replay expectations, optional
  Observatory sidecars, opaque semantic packet bindings, witness receipts,
  challenge vectors, and reproduction receipts.
- Added strict capsule parsing with duplicate-key rejection, floating-point
  rejection, canonical JSON digesting, and domain-separated capsule/core/
  semantic-packet transport digests.
- Added structured rejection traces that preserve the exact failure layer and
  whether core verification had already passed.

### JULIAN Memory CLI
- Added `julian memory create`, `verify`, `replay`, `challenge`, `inspect`,
  `explain-boundary`, and `export`.
- Added challenge execution on mutated copies only, with expected layer/code
  matching for capsule, core, Rootprint, replay, sidecar, and semantic binding
  mutations.
- Kept memory verification offline by default and independent from the network
  feature.

### Truth Boundary And Conformance
- Added Memory Capsule, memory CLI, memory conformance, truth-boundary, and
  soundness/scope documentation.
- Added Rust and CLI integration tests proving valid capsule verification,
  replay, challenge behavior, strict parser rejection, and semantic mutation
  rejection without changing core validity.
- Updated development-only `slbit` usage for the 3.0 Meaning Observatory path while preserving Power House
  runtime independence from `slbit`.
- Upgraded the network stack to `libp2p` 0.56.0, removing the yanked `core2`
  transitive dependency from the release lockfile.

## v0.3.12 - 2026-06-19

### Campaign Acceptance Hardening
- Made controlled drills wait for complete cross-region telemetry convergence
  after the affected service becomes active, with every intermediate recovery
  probe retained in the hash-chained evidence journal.
- Added explicit final gates requiring zero failed samples, zero RPC errors,
  campaign-wide RPC p95 latency at or below 1,000 milliseconds, and successful
  completion of every scheduled or manual drill.
- Added live acceptance-gate telemetry to the dedicated campaign page without
  adding campaign UI to the main observatory.
- Added delayed-convergence and independent final-gate regression tests.

## v0.3.11 - 2026-06-19

### 72-Hour Reliability Campaign
- Added an external campaign controller with one-minute cross-region samples,
  bounded hourly RPC bursts, resume-safe state, telemetry-gap accounting, and
  a SHA-256 hash-chained evidence journal.
- Added safety-gated validator failover, observer-intake recovery, and
  observer-registry replica reconstruction drills without changing validator
  membership, keys, genesis, or quorum.
- Added atomic live campaign publication to every regional status API and a
  dedicated responsive campaign page at `mfenx.com/campaign.html`.
- Added mutation, alert-gate, interrupted-drill, evidence-chain, configuration,
  status integration, and browser contract tests.

## v0.3.10 - 2026-06-19

### Intake Service Hardening
- Made the executable monitoring library path traversable by the dedicated
  unprivileged intake user while keeping configuration and state restricted.
- Moved verified secondary observer-registry replicas into the monitoring
  service's existing writable state directory instead of weakening
  `ProtectSystem=strict`.
- Added deployment contract checks for both systemd hardening boundaries.

## v0.3.9 - 2026-06-19

### Deployment Hotfix
- Quoted the observer admission tracking-route expression so Nginx parses the
  `{32}` tracking ID length as a regular-expression quantifier.
- Added a deployment contract assertion for the quoted route before production
  rollout.

## v0.3.8 - 2026-06-19

### Secure Observer Admission
- Added direct signed observer registration intake with persisted tracking IDs,
  asynchronous verification states, bounded storage, rate limiting, and
  retryable health checks.
- Reused the native Rust observer verifier for signature, chain, expiry,
  public-key, peer-ID, endpoint, and complete-registry uniqueness checks.
- Added exact live metrics identity and public p2p reachability checks before
  any observer can be promoted.
- Added replay rejection, exact-duplicate idempotency, atomic registry
  replacement, rollback history, and verified import of existing observers.

### Operations And Adoption
- Added `julian observer submit` direct upload and `julian observer status`
  tracking while retaining `--no-upload` for offline packaging.
- Replaced the website's manual issue handoff with direct submission, live
  status polling, and retry controls that never request a private key.
- Added a dedicated unprivileged intake service, canonical primary registry,
  verified secondary replication, tag-restricted internal transport, external
  health probing, and critical alerting.
- Kept observer admission structurally separate from validator membership,
  genesis, quorum, finality, and local verification outcomes.

### Conformance
- Added signature, chain, peer-ID, expiry, unknown-field, endpoint-identity,
  duplicate, replay, rate-abuse, CORS, malformed-body, oversized-body, atomic
  rollback, registry-replication, CLI, browser, and end-to-end HTTP tests.

## v0.3.7 - 2026-06-14

### Human-Observable Proofs
- Added the non-core `ObservatorySidecar` format for binding opaque semantic
  packets to exact Rootprint branch IDs and canonical replay state.
- Integrated the independent zero-dependency `slbit` crate through examples,
  tests, and conformance vectors without adding it to Power House runtime
  dependencies.
- Added deterministic semantic mutation tests proving that sidecar changes
  reject presentation integrity while Power House core verification remains
  unchanged.

### CLI And Observatory
- Added offline `julian observatory verify` for Rootprint-first sidecar
  verification.
- Added a browser-verified semantic DAG with node colors, icons, layer labels,
  claims, packet digests, and expandable transcript rounds.
- Added browser verification for Rootprint replay, sidecar, `slbit` transcript,
  and packet digests before semantic rendering.

### Conformance And Documentation
- Added reproducible `conformance/slbit-v1` vectors and the bundled
  `luminous-valid.json` public artifact.
- Added the complete Power House + `slbit` integration guide and rustdoc links.
- Extended CI and the public Observatory contract gate across the new artifact
  and rendering path.

## v0.3.6 - 2026-06-14

### Identity Layer
- Added immutable `Identity` envelopes over `.pha` artifacts and validated
  `RootprintId` values.
- Added deterministic create, fork, merge, verify, replay, and equivalence
  operations without requiring network connectivity.
- Added `julian identity` commands for the complete identity lifecycle.

### Rootprint And `.pha`
- Added canonical Rootprint replay state and domain-separated replay
  fingerprints.
- Added deterministic whole-graph union and graph equivalence.
- Canonicalized replay sequence from graph ancestry while retaining backward
  compatibility with larger parent-before-child sequence gaps.
- Added optional `.pha` `identity_root` bindings while preserving every legacy
  v1 core fingerprint and keeping external attachments outside core identity.

### SDK And Conformance
- Added matching Rust and Python identity operations.
- Added identity, graph, replay, CLI, merge reproducibility, mutation, and
  cross-SDK conformance tests and vectors.
- Added identity API examples and normative identity documentation.

### Licensing
- Standardized Power House v0.3.6 and later on `AGPL-3.0-only`.
- Added `LICENSE-CHANGE.md` to preserve the licensing history of releases
  through v0.3.5.

## v0.3.5 - 2026-06-13

### Monitoring Hotfix
- Corrected Prometheus file-discovery permissions from private health-state
  mode to world-readable public target metadata mode.
- Retained `0640` protection for detailed validator health state.
- Added regression assertions for validator discovery, system discovery, and
  private state-file permissions.
- Verified all three production validator and system targets are dynamically
  discovered and reporting `up`.

## v0.3.4 - 2026-06-13

### Signed Validator Registry
- Added versioned validator registrations signed by each node's existing
  Ed25519 identity.
- Bound every registration to its derived libp2p peer ID, chain ID, p2p
  address, operator, region, monitoring endpoints, and validity window.
- Required explicit admission by the active validator policy before a record
  can affect public validator totals.
- Added `julian validator-registry create`, `assemble`, and `verify`.

### Live Identity And Health
- Added `powerhouse_node_identity` metrics so the registry reconciler can
  compare the live node ID, peer ID, public key, and chain ID with the signed
  registration.
- Replaced hardcoded Prometheus validator targets with atomic file discovery.
- Added concurrent validator and system health probes, bounded responses,
  redirect rejection, stale-state detection, and last-known-good discovery
  preservation when registry verification fails.
- Updated the public status API and website to report dynamic registered and
  healthy validator totals independently from peer-link observations.

### Safety And Testing
- Kept monitoring enrollment separate from persisted consensus membership and
  quorum transitions.
- Added signature mutation, identity mismatch, expiration, duplicate,
  unadmitted-key, stale-state, dynamic-count, deployment-bundle, and
  reconciliation tests.
- Retained the existing three-validator finalized network while making
  monitoring discovery ready for controlled future validator admission.

## v0.3.3 - 2026-06-13

### Documentation
- Corrected every Primary Rust API link to the defining rustdoc module so the
  GitHub and crates.io README links resolve to populated docs.rs item pages.
- Added a direct rustdoc link for the `prove_with_rootprint!` macro.
- Added a generated-document validation gate that rejects missing, empty, or
  noncanonical README API targets before release.

### Orbital Observatory
- Rebuilt the public instrument around a brighter NASA day/night Earth,
  proof-reactive point shell, selected-city signal geometry, and animated
  routes between the three production validator regions.
- Added live public RPC state, block height, validator count, and peer count to
  the primary control surface.
- Added explicit focus, network, zoom, reset, sound, and motion controls plus
  direct URL state for proof mode, city, time offset, and open drawer.
- Expanded the Observatory with Amsterdam, a solar-position track, and
  selectable `sfo3`, `nyc3`, and `ams3` quorum controls.
- Added a CI contract test for all browser control bindings and immutable
  Rootprint, PHSPv1, PHSMv1, and PHCPv1 artifact sizes and hashes.

### Release Governance
- Decoupled the active software release from historical network benchmark
  identity, preserving measured v0.3.2 results without relabeling them.
- Synchronized Rust, Python, container, website, network, and operator-facing
  release labels for v0.3.3.

## v0.3.2 - 2026-06-12

### Public Network
- Added a health-checked rolling validator deployment with automatic rollback
  and post-restart binary/RPC version verification.
- Added Prometheus, Alertmanager, blackbox exporter, node exporter, and Grafana
  deployment automation for the three-region production topology.
- Added automatic node recovery with restart cooldowns and Slack/PagerDuty
  alert delivery support.
- Added a public status API and website status console for validator health,
  RPC reachability, block height, peer connections, and rolling uptime.
- Added DigitalOcean Terraform for validators, firewall rules, and the global
  RPC edge.

### Operations
- Standardized the public endpoint name as **LAX MFENX RPC**.
- Added node operator, incident response, load testing, network roadmap, and
  testnet-to-mainnet guides.
- Added release consistency enforcement across Rust, Python, documentation,
  website labels, chain metadata, Docker tags, and Git tags.
- Added a connected-peer Prometheus gauge for isolation detection.
- Renamed the live global edge to `lax-mfenx-rpc`, enabled HTTP-to-HTTPS
  redirection and strong TLS, and corrected ChainList metadata to the verified
  canonical endpoint.
- Verified controlled backend failover, automatic validator recovery, and a
  zero-error 69.114 requests/second single-origin read-only load profile.

## v0.3.1 - 2026-06-12

### Documentation
- Rebuilt the GitHub and crates.io README around Power House Archive,
  Rootprint, proof profiles, SDKs, and current network operations.
- Replaced the legacy rustdoc introduction with current `.pha`, Rootprint,
  sum-check, sparse proof, and feature documentation.
- Added an authoritative documentation index that separates current guides
  from retained historical material.
- Updated active protocol, SDK, verification, Observatory, RPC, and operations
  guides to the v0.3.1 release surface.
- Added docs.rs metadata to build all features and a CI gate that rejects
  rustdoc warnings.
- Fixed existing rustdoc markup and link warnings.

### Metadata
- Updated the crates.io description and keywords for portable provenance and
  Rootprint.
- Synchronized the bundled Python SDK and public verifier release labels.

## v0.3.0 - 2026-06-12

### Added
- Power House Archive (`.pha`) v1 with deterministic core fingerprints.
- Rootprint v1 navigation, forking, merging, equivalence, and graph verification.
- The `prove_with_rootprint!` macro and `julian rootprint` command family.
- Zero-dependency Python SDK with Rust-compatible conformance vectors.
- Browser-native Rootprint and `.pha` verification on mfenx.com.
- Reproducible v0.3.0 provenance, branching, scale, and verification benchmarks.

### External Proof Attachments
- Added EPA as optional transport data inside `embedded_proof`.
- Omitted the field when unused through `skip_serializing_if = "Option::is_none"`.
- Excluded EPA from core fingerprints, branch IDs, graph validity, and equivalence.
- Added explicit attachment integrity and caller-supplied semantic verification.
- Added mutation tests proving EPA changes preserve core validity while core
  mutations reject.

### Performance
- Changed Rootprint reachability verification to linear graph traversal.
- Published measured release results for `2^70`, `2^4096`, core provenance, and
  a 2,049-branch graph. Timings are machine-dependent measurements.

## v0.2.2 - 2026-06-05

### Added
- Canonical small `PHSPv1`/`PHSMv1`/`PHCPv1` conformance vectors and manifest.
- Property-based dense-equivalence tests and full single-byte mutation rejection.
- Reproducible soundness-budget and benchmark-report tools.
- Security model, falsifiable research protocol, and primary-source prior-art review.
- Orbital Observatory v2 with live solar geometry, lunar telemetry, searchable
  world clocks, a 48-hour celestial timeline, and direct globe interaction.

### Security
- Enforced deterministic primality validation for every Rust `Field`.
- Fixed near-`u64::MAX` field addition overflow.
- Added matching Python primality validation.
- Added decoder limits for variables, terms, degree, seeds, and total incidences.
- Rejected oversized polynomial degrees before allocation.

### Documentation
- Streamlined the crate README and documentation index.
- Removed the obsolete research-claim policy document.
- Updated the observatory documentation link and release label.
- Expanded the observatory operations guide and visual-source attribution.

### Website
- Connected all four public proof modes to interactive orbital telemetry and
  shareable browser verification results.
- Added responsive NASA Earth textures, optimized visual assets, mobile
  observatory controls, WebGL fallback, and reduced-memory artifact hashing.
- Rebuilt the public experience as a full-screen proof instrument with a
  generated computational lattice, proof-reactive WebGL geometry, a technical
  evaluation intake, and a responsive verification transcript.
- Added local `PHSPv1` and paired `PHSMv1`/`PHCPv1` release verification.
- Fixed gzip-expanded artifact streaming by validating canonical uncompressed
  sizes instead of allocating from the HTTP `Content-Length` header.

## v0.2.1 - 2026-06-05

### Added
- Closed-form constant sum-check over `2^70` Boolean points.
- Seeded-affine sum-check over configurable domains, demonstrated at `2^4096`.
- Stable `PHSPv1` million-round seeded sparse certificates.
- Stable `PHSMv1` external sparse workloads and commitment-bound `PHCPv1` proofs.
- Separately implemented standard-library Python verifier for both sparse formats.
- Unified verification guide and reproducible reference artifacts.

### Changed
- Combined the v0.2 network, migration, rollup, and operations line with the
  large-domain proof work.
- Normalized the source manifest and expanded packaged documentation.
- Tightened public claims to distinguish implicit-domain scale from arbitrary
  computation, succinct verification, and established novelty.

## v0.1.58 - 2026-02-18

### Added
- External DA publisher pipeline with receipts (HTTP relay + Ethereum anchoring support).
- Permissionless join guide, community onboarding, tokenomics, and bounty policy docs.
- Dockerfile + compose for community node operators.

### Changed
- Stake governance tuned for 5-of-7 signer threshold; membership expanded for multi-node scale.
- Shard gossip bridging + quorum/BFT flow tightened for stable finality.
- Ops references refreshed (mainnet launch guidance + governance policy notes).

## v0.1.54 — 2026-02-08

### Changed
- Production ops hardening: shared node env files, new launcher script, and systemd security guards.
- Added healthcheck, backup, and log-export timers with alert hooks.
- Introduced release deployment/rollback helpers.
- Bumped crate/docs to `0.1.54` and synchronized README, ops notes, training binder, mainnet launch notes, and Protocol Manual version stamps.

## v0.1.49 — 2025-11-11

### Changed
- Bumped crate/docs to `0.1.49`; synchronized README, Protocol Manual, and schema samples. Generic `0.1.x` references remain as-is by design.

## v0.1.48 — 2025-11-09

### Changed
- Bumped crate/docs to `0.1.48` and updated the transcript ABNF (`numbers = number *(SP number)`), regenerating the Protocol Manual PDF to keep the canonical format aligned with the crate.

## v0.1.47 — 2025-11-08

### Changed
- Clarified transcript digest framing (binary layout, non-participating lines), documented the exact Merkle hash domain/markers, added the normative fold-digest framing, tightened ABNF to exactly 64 hex characters, and refreshed the Protocol Manual/PDF accordingly.

## v0.1.46 — 2025-11-08

### Changed
- Normalised transcript examples to include a space after every `statement:/transcript:/round_sums:/final:` colon, and bumped all version references/PDF output to `0.1.46`.

## v0.1.45 — 2025-11-08

### Changed
- Tightened the Protocol Manual transcript grammar (ABNF cardinality, historical `final_eval` note), clarified JSON/Merkle disclaimers, standardised “fold digest” terminology, and bumped all version references/PDF output to `0.1.45`.

## v0.1.44 — 2025-11-08

### Changed
- Corrected Protocol Manual inconsistencies (hash tables, transcript grammar, challenge/merkle descriptions, Chapter VI challenge wording), rebuilt the PDF, and bumped all version strings to `0.1.44`.

## v0.1.43 — 2025-11-08

### Changed
- Bumped crate/docs to `0.1.43` and removed stray nested `powerhouse/` + `publicpower/` directories so the workspace matches the published layout exactly.

## v0.1.42 — 2025-11-08

### Changed
- Ledger parsers now ignore non-`ledger_*.txt` files, accept `# challenge_mode`/`# fold_digest` comment lines, load `fold_digest.txt` hints, and include metadata in anchor files/JSON (`challenge_mode`, `fold_digest`, `crate_version`).
- Updated the hash-pipeline demo to anchor the actual proof transcript (not the genesis stub), regenerate the fold digest/field value, refresh bootstrap logs, and synchronize every README/book/training reference with the new constants.

## v0.1.41 — 2025-11-07

### Changed
- Title page and Chapter I now reference version `0.1.41` so the manual, crate metadata, and release stay aligned.

## v0.1.40 — 2025-11-07

### Changed
- Corrected the hypercube holo-map axes and vertex labels, added the explicit orientation legend, and regenerated the PDF to match.

## v0.1.39 — 2025-11-07

### Changed
- Realigned the hypercube holo-map ASCII diagram in `docs/book_of_power.md` and regenerated the PDF so inspectors receive the precise geometry reference.

## v0.1.38 — 2025-11-07

### Changed
- Fully renumbered each chapter (no ghost indices) and documented fallback typography for the Protocol Manual PDF.
- Added explicit version-lock blurb plus challenge-mode metadata in transcripts/anchors.
- Regenerated `docs/book_of_power.pdf` to match the finalized manual.

## v0.1.37 — 2025-11-07

### Added
- Transcript ABNF, hash framing pseudocode, challenge derivation notes, Merkle capsule spec, JSON schema sketch, metrics crib sheet, and glossary inside `docs/book_of_power.md`.
- Golden test vectors (ledgers, fold digest, anchor root) plus new Spec Compliance checklist in `docs/training_binder.md`.

### Changed
- Clarified fold digest persistence, field reduction endianness, temp-path overrides, key-handling cautions, and CI guardrails.
- Regenerated `docs/book_of_power.pdf` with the updated content.



## v0.1.36 — 2025-11-07

### Changed
- Fixed manual wording to remove disallowed terminology and regenerated the published PDF.

## v0.1.35 — 2025-11-07

### Added
- Ritual ASCII visualizations (hex sigil, hypercube map, anchor cross-section, challenge waterfall, compliance seal) directly into `docs/book_of_power.md` so auditors get instant visual cues.
- `docs/training_binder.md` operator packet covering field drills, transcript printouts, challenge logs, and signature blocks for compliance.
- `docs/book_of_power.tex` + generated PDF export for sharing the manual without depending on local markdown renderers.

### Changed
- Wrapped the TeX build with `fvextra` to break long lines cleanly, keeping ledger commands/URLs readable in the PDF.
- Bumped crate version to `0.1.35` to mark this documentation-heavy release.

Security-upgrade candidate, unreleased

- Pin the optional RISC Zero verifier and guest SDK to 3.1.0, patched circuits
  to 4.1.0, and the replacement Groth16 verifying key for
  GHSA-g6qg-9j8p-7j87. Earlier receipts require regeneration.
- Preserve the historical guest binary and add a separately versioned guest
  rebuilt from the pinned Docker image. A legacy PHA fixture verifies its core
  identity but must fail protocol-specific receipt verification. Generic PHA
  and Rootprint fingerprint algorithms are unchanged.
