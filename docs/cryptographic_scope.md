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

They are outside any FIPS 140-3 module boundary and outside CNSA 2.0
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
| Plain Ed25519 node identities and signatures | Elliptic-curve discrete log | Accepted during migration. Hybrid Ed25519 + ML-DSA-87 is available; `PH_SIGNATURE_POLICY=hybrid` refuses plain Ed25519. |
| Plain Noise transport (X25519) | Elliptic-curve discrete log | Accepted during migration. The ML-KEM-1024 layer is offered first; `PH_TRANSPORT_POLICY=ml-kem-1024` refuses plain Noise. |
| EIP-1559 (type `0x02`) secp256k1 account transactions | Elliptic-curve discrete log | Accepted for Ethereum wallet compatibility. Type `0x51` ML-DSA-87 transactions are available; `PH_ACCOUNT_SIGNATURE_POLICY=ml-dsa-87` refuses new secp256k1 transactions. |
| libp2p peer IDs and Noise static-key authentication | Ed25519 | In use. libp2p has no ML-DSA peer identities; application messages are authenticated by hybrid ML-DSA-87 signatures instead. |

Composite and Succinct RISC Zero receipts are hash-based STARKs and do not
rely on the assumptions above.

## Post-quantum migration

### Signatures: hybrid Ed25519 + ML-DSA-87

A hybrid identity is the 32-byte Ed25519 key followed by the 2,592-byte
ML-DSA-87 (FIPS 204) key, base64-encoded in the same `public_key` fields
that already carry Ed25519 keys. Because the ML-DSA-87 key is part of the
identity string, membership lists, multisig signer sets, stake maps,
validator sets and admission lists bind it. A forged Ed25519 signature alone
never authenticates a hybrid identity. The libp2p peer ID stays derived from
the Ed25519 component.

A hybrid signature is the Ed25519 signature over
`power_house:hybrid-signature:v1\0 || payload` followed by the ML-DSA-87
signature over `payload` with context `power_house:ml-dsa-87:v1` (4,691
bytes in total). Both must verify. Signing is deterministic. The ML-DSA-87
key is derived from the existing Ed25519 secret seed with the domain
`power_house:ml-dsa-87:seed:v1\0`, so existing key files and `ed25519://`
seeds keep working. Recovering an Ed25519 signing scalar does not reveal the
seed, so it does not reveal the ML-DSA-87 key.

| Setting | Values | Default |
| --- | --- | --- |
| `PH_SIGNING_ALGORITHM` | `ed25519`, `hybrid` | `ed25519` |
| `PH_SIGNATURE_POLICY` | `ed25519-or-hybrid`, `hybrid` | `ed25519-or-hybrid` |

A malformed value stops the node instead of falling back.

### Transport: ML-KEM-1024 over Noise

Connections negotiate `/power-house/noise-mlkem1024/1.0.0` before `/noise`.
After the Noise XX handshake (with a protocol-specific prologue), the dialer
sends a fresh ML-KEM-1024 (FIPS 203) encapsulation key and the listener
returns a ciphertext. HKDF-SHA-384 over the shared secret, the key, the
ciphertext and both peer IDs gives one AES-256-GCM key per direction. Every
later byte is carried in sealed frames (at most 16 KiB of plaintext, a
64-bit counter nonce per direction) inside the Noise channel. A recorded
session therefore needs both X25519 and ML-KEM-1024 broken to read.

`PH_TRANSPORT_POLICY` is `prefer-ml-kem` (default: offer ML-KEM first, also
accept `/noise`) or `ml-kem-1024` (offer and accept only the ML-KEM layer).
The required setting also closes the negotiation downgrade that an active
attacker could otherwise force by removing the post-quantum protocol.

### Accounts: ML-DSA-87 transactions

Type `0x51` transactions are RLP lists of chain ID, nonce, priority fee,
maximum fee, gas limit, recipient, value, empty calldata, an empty access
list, the sender's ML-DSA-87 public key and its signature. The signature
covers `0x51 || RLP(first ten fields)` with context
`power_house:native-tx:ml-dsa-87:v1`. The sender address is the last 20
bytes of `keccak256(power_house:ml-dsa-87-account:v1\0 || public key)`.
`eth_sendRawTransaction` accepts both types. `sign_ml_dsa_transfer` builds a
transfer from a 32-byte seed.

`PH_ACCOUNT_SIGNATURE_POLICY` is `any` (default) or `ml-dsa-87`. The policy
applies when transactions are admitted or proposed. Finalized blocks replay
under the rules they were finalized with.

### Migration order

1. Upgrade every node. Defaults accept both old and new forms, and upgraded
   nodes reach each other over the ML-KEM layer automatically.
2. Set `PH_SIGNING_ALGORITHM=hybrid` on each node. Replace its entry in
   membership lists, multisig state, validator sets and stake records with
   the hybrid identity it prints (`julian` identity commands print the
   identity under the configured algorithm). Re-register validators and
   observers.
3. When every identity is hybrid, set `PH_SIGNATURE_POLICY=hybrid` and
   `PH_TRANSPORT_POLICY=ml-kem-1024` network-wide.
4. Move balances to ML-DSA-87 accounts, then set
   `PH_ACCOUNT_SIGNATURE_POLICY=ml-dsa-87`.
