//! Networking primitives for the JULIAN Protocol (MFENX Power-House Network).
//!
//! These modules are gated behind the `net` Cargo feature and provide the
//! functionality required by the `julian net` CLI commands: JSON schemas for
//! anchors and envelopes, signing helpers, and the libp2p swarm orchestration
//! that powers the public testnet mode.

/// Availability attestations and quorum helpers.
pub mod attestation;
/// Erasure coding helpers and commitments.
pub mod availability;
/// Data-availability blob schema and envelope types.
pub mod blob;
/// Anchor checkpoint helpers for fast sync.
pub mod checkpoint;
/// Governance policy implementations for membership rotation.
pub mod governance;
/// Migration mode helpers and feature switches.
pub mod migration;
/// Quorum-finalized native transfer chain used by the wallet RPC.
pub mod native_chain;
/// Identity admission policy helpers.
pub mod policy;
pub mod pq_transport;
/// MetaMask-compatible EVM JSON-RPC facade for native token balances.
pub mod rpc;
/// Machine-readable schema types shared across the network CLI and swarm.
pub mod schema;
/// Deterministic key derivation and ed25519 signing helpers.
pub mod sign;
/// Durable stake/balance store for fee enforcement and slashing.
pub mod stake_registry;
/// Libp2p orchestration layer and networking runtime.
pub mod swarm;
/// Signed validator registration and identity validation.
pub mod validator_registry;

pub use attestation::{aggregate_attestations, Attestation, AttestationQuorum};
pub use availability::{encode_shares, share_proof, verify_sample, ShareCommitment};
pub use blob::{BlobCodecError, BlobEnvelope, BlobJson, SCHEMA_BLOB, TOPIC_BLOBS};
pub use checkpoint::{
    anchor_hasher, latest_log_cutoff, load_latest_checkpoint, write_checkpoint, AnchorCheckpoint,
    CheckpointError, CheckpointSignature,
};
pub use governance::{
    GovernanceUpdate, MembershipPolicy, MigrationAnchor, MigrationProposal, MultisigPolicy,
    PolicyUpdateError, StakePolicy, StaticPolicy,
};
pub use migration::{migration_mode_frozen, refresh_migration_mode_from_env};
pub use native_chain::{
    NativeChainCommand, NativeChainMessage, NativeChainMessagePayload, NativeChainRuntime,
    NativeChainState, SharedNativeChainState, NATIVE_CHAIN_TOPIC,
};
pub use policy::{IdentityPolicy, PolicyError};
pub use rpc::{run_evm_rpc_server, EvmRpcConfig};
pub use schema::{AnchorEnvelope, AnchorJson, AnchorVoteJson, SCHEMA_VOTE};
pub use sign::{
    decode_public_key_base64, decode_signature_base64, encode_public_key_base64,
    encode_signature_base64, encrypt_identity_base64, identity_base64, load_encrypted_identity,
    load_or_derive_keypair, sign_base64, sign_payload, signature_policy, signing_algorithm,
    verify_signature, verify_signature_base64, verify_signature_base64_with_policy,
    Ed25519KeySource, KeyError, KeyMaterial, PublicIdentity, SignaturePolicy, SigningAlgorithm,
};
pub use stake_registry::StakeRegistry;
pub use swarm::{run_network, NamespaceRule, NetConfig, NetworkError};
pub use validator_registry::{
    ObserverRegistration, ObserverRegistry, ValidatorRegistration, ValidatorRegistry,
    ValidatorRegistryError, OBSERVER_REGISTRATION_SCHEMA, OBSERVER_REGISTRY_SCHEMA,
    VALIDATOR_REGISTRATION_SCHEMA, VALIDATOR_REGISTRY_SCHEMA,
};
