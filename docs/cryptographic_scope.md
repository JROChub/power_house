# Cryptographic Scope and Post-Quantum Status

This page states which parts of Power House are cryptographic mechanisms,
which are not, and which rely on quantum-vulnerable assumptions.

## Not cryptographic modules

- **Sparse sum-check certificates** (`PHSPv1`, `PHCPv1`, `PHSRv1`, `PHCRv1`)
  are deterministic-replay certificates over a public polynomial. The verifier
  recomputes every round from the polynomial itself. They provide no secrecy,
  no authentication of the producer, and are not a signature, key-establishment
  or encryption scheme. BLAKE2b-256 is used for transcript binding and
  polynomial commitment only.
- **Hop correlation and replay analysis** are measurement and consistency
  tools. They make no security claim.

These are outside any FIPS 140-3 module boundary and outside CNSA 2.0
algorithm requirements.

## Repeated sparse certificates

`PHSRv1` and `PHCRv1` carry `SPARSE_REPETITIONS = 3` transcripts whose
challenges are derived under distinct domains. They are the recommended
formats for new certificates, because a verifier that checks only round
consistency and the final evaluation over a 64-bit field has an error bound
near `num_vars / p` per transcript, and the repetitions must all hold at once.
`PHSPv1` and `PHCPv1` are unchanged and remain verifiable.

## Quantum-vulnerable mechanisms

| Mechanism | Assumption | Status |
| --- | --- | --- |
| `power-house/sfcs-zk-private-add/v1-draft`, `power-house/sfcs-zk-private-vm/v1-draft` | Discrete log on Baby Jubjub (BN254 scalar field) | **Deprecated.** Draft profiles, not a whole-trace proof. Do not use for new work; use `power-house/sfcs-risc0-private-vm/v1`. |
| RISC Zero Groth16 receipts | BN254 pairings | Rejected under `SfcsRisc0ReceiptPolicy::stark_only()` / `--stark-only`. |
| Network identities (Ed25519, secp256k1) and Noise transport (X25519) | Elliptic-curve discrete log | In use. Migration to ML-DSA-87 and ML-KEM-1024 is not yet implemented. |

Composite and Succinct RISC Zero receipts are hash-based STARKs and do not
rely on the assumptions above.
