#![cfg(feature = "net")]

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey, SECRET_KEY_LENGTH};
use libp2p::identity;
use rand_core::OsRng;
use sha2::{Digest, Sha512};
use std::{
    error::Error,
    fmt, fs,
    path::{Path, PathBuf},
};

/// Describes how an ed25519 key should be obtained.
#[derive(Debug, Clone)]
pub enum Ed25519KeySource {
    /// Deterministic key derived from an `ed25519://` seed string.
    Seed(String),
    /// Load the secret key material from the provided file path.
    File(PathBuf),
    /// Use a freshly generated random key (fallback when nothing is supplied).
    Random,
}

impl Ed25519KeySource {
    /// Parses a `--key` CLI argument into a concrete key source.
    pub fn from_spec(spec: Option<&str>) -> Self {
        match spec {
            Some(value) if value.starts_with("ed25519://") => {
                Self::Seed(value.trim_start_matches("ed25519://").to_string())
            }
            Some(value) if !value.is_empty() => Self::File(PathBuf::from(value)),
            _ => Self::Random,
        }
    }
}

/// Cached ed25519 key material used by the networking layer.
#[derive(Debug, Clone)]
pub struct KeyMaterial {
    /// Signing key used to produce ed25519 signatures.
    pub signing: SigningKey,
    /// Verifying key associated with `signing`.
    pub verifying: VerifyingKey,
    /// Libp2p keypair derived from the same secret bytes.
    pub libp2p: identity::Keypair,
}

/// Errors reported while loading or decoding key material.
#[derive(Debug, Clone)]
pub enum KeyError {
    /// Underlying filesystem I/O failure.
    Io(String),
    /// Base64, hex, or ed25519 parsing failure.
    Decode(String),
    /// Buffer did not match the expected secret-key length.
    InvalidLength(usize),
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "key I/O error: {err}"),
            Self::Decode(err) => write!(f, "key decode error: {err}"),
            Self::InvalidLength(len) => write!(f, "unexpected key length: {len}"),
        }
    }
}

impl Error for KeyError {}

/// Loads or derives key material according to the source specification.
pub fn load_or_derive_keypair(source: &Ed25519KeySource) -> Result<KeyMaterial, KeyError> {
    let secret_bytes = match source {
        Ed25519KeySource::Seed(seed) => derive_key_from_seed(seed),
        Ed25519KeySource::File(path) => load_key_from_file(path),
        Ed25519KeySource::Random => generate_random_key(),
    }?;
    key_material_from_secret(secret_bytes)
}

/// Encodes a public key as base64.
pub fn encode_public_key_base64(verifying: &VerifyingKey) -> String {
    BASE64.encode(verifying.to_bytes())
}

/// Encodes a signature as base64.
pub fn encode_signature_base64(sig: &Signature) -> String {
    BASE64.encode(sig.to_bytes())
}

/// Decodes a base64 signature.
pub fn decode_signature_base64(input: &str) -> Result<Signature, KeyError> {
    let bytes = BASE64
        .decode(input)
        .map_err(|err| KeyError::Decode(err.to_string()))?;
    Signature::from_slice(&bytes).map_err(|err| KeyError::Decode(err.to_string()))
}

/// Decodes a base64 public key.
///
/// For a hybrid identity this is the Ed25519 component (the libp2p identity);
/// use [`PublicIdentity`] or [`verify_signature_base64`] to authenticate it.
pub fn decode_public_key_base64(input: &str) -> Result<VerifyingKey, KeyError> {
    Ok(PublicIdentity::from_base64(input)?.ed25519)
}

fn derive_key_from_seed(seed: &str) -> Result<[u8; SECRET_KEY_LENGTH], KeyError> {
    let mut hasher = Sha512::new();
    hasher.update(seed.as_bytes());
    let digest = hasher.finalize();
    let mut secret = [0u8; SECRET_KEY_LENGTH];
    secret.copy_from_slice(&digest[..SECRET_KEY_LENGTH]);
    Ok(secret)
}

fn derive_key_from_passphrase(passphrase: &str) -> [u8; SECRET_KEY_LENGTH] {
    let mut hasher = Sha512::new();
    hasher.update(passphrase.as_bytes());
    let digest = hasher.finalize();
    let mut key = [0u8; SECRET_KEY_LENGTH];
    key.copy_from_slice(&digest[..SECRET_KEY_LENGTH]);
    key
}

/// Encrypts the signing key bytes with the passphrase and returns base64.
pub fn encrypt_identity_base64(signing: &SigningKey, passphrase: &str) -> String {
    let mask = derive_key_from_passphrase(passphrase);
    let secret = signing.to_bytes();
    let mut cipher = [0u8; SECRET_KEY_LENGTH];
    for (idx, byte) in secret.iter().enumerate() {
        cipher[idx] = byte ^ mask[idx];
    }
    BASE64.encode(cipher)
}

fn load_key_from_file(path: &Path) -> Result<[u8; SECRET_KEY_LENGTH], KeyError> {
    let contents = fs::read(path).map_err(|err| KeyError::Io(err.to_string()))?;
    if contents.len() == SECRET_KEY_LENGTH {
        let mut secret = [0u8; SECRET_KEY_LENGTH];
        secret.copy_from_slice(&contents);
        return Ok(secret);
    }
    if let Ok(text) = std::str::from_utf8(&contents) {
        let trimmed = text.trim();
        if trimmed.len() == SECRET_KEY_LENGTH * 2 && trimmed.chars().all(|c| c.is_ascii_hexdigit())
        {
            let mut secret = [0u8; SECRET_KEY_LENGTH];
            for (idx, chunk) in trimmed.as_bytes().chunks(2).enumerate() {
                let hex = std::str::from_utf8(chunk).unwrap();
                secret[idx] =
                    u8::from_str_radix(hex, 16).map_err(|err| KeyError::Decode(err.to_string()))?;
            }
            return Ok(secret);
        }
        if let Ok(decoded) = BASE64.decode(trimmed) {
            return bytes_to_secret(decoded);
        }
    }
    bytes_to_secret(contents)
}

fn generate_random_key() -> Result<[u8; SECRET_KEY_LENGTH], KeyError> {
    let mut rng = OsRng;
    let signing = SigningKey::generate(&mut rng);
    Ok(signing.to_bytes())
}

/// Loads a passphrase-protected identity file.
pub fn load_encrypted_identity(path: &Path, passphrase: &str) -> Result<KeyMaterial, KeyError> {
    let contents = fs::read_to_string(path).map_err(|err| KeyError::Io(err.to_string()))?;
    let cipher = BASE64
        .decode(contents.trim())
        .map_err(|err| KeyError::Decode(err.to_string()))?;
    if cipher.len() != SECRET_KEY_LENGTH {
        return Err(KeyError::InvalidLength(cipher.len()));
    }
    let mask = derive_key_from_passphrase(passphrase);
    let mut secret = [0u8; SECRET_KEY_LENGTH];
    for (idx, byte) in cipher.iter().enumerate() {
        secret[idx] = byte ^ mask[idx];
    }
    key_material_from_secret(secret)
}

fn keypair_from_secret(secret: &[u8; SECRET_KEY_LENGTH]) -> Result<identity::Keypair, KeyError> {
    let secret = identity::ed25519::SecretKey::try_from_bytes(*secret)
        .map_err(|err| KeyError::Decode(err.to_string()))?;
    let ed = identity::ed25519::Keypair::from(secret);
    Ok(identity::Keypair::from(ed))
}

fn key_material_from_secret(
    secret_bytes: [u8; SECRET_KEY_LENGTH],
) -> Result<KeyMaterial, KeyError> {
    let signing = SigningKey::from_bytes(&secret_bytes);
    let verifying = signing.verifying_key();
    let libp2p = keypair_from_secret(&secret_bytes)?;
    Ok(KeyMaterial {
        signing,
        verifying,
        libp2p,
    })
}

fn bytes_to_secret(bytes: impl AsRef<[u8]>) -> Result<[u8; SECRET_KEY_LENGTH], KeyError> {
    let bytes = bytes.as_ref();
    if bytes.len() != SECRET_KEY_LENGTH {
        return Err(KeyError::InvalidLength(bytes.len()));
    }
    let mut secret = [0u8; SECRET_KEY_LENGTH];
    secret.copy_from_slice(bytes);
    Ok(secret)
}

/// Signs a payload with the provided signing key.
pub fn sign_payload(signing: &SigningKey, payload: &[u8]) -> Signature {
    signing.sign(payload)
}

/// Verifies a signature against the payload using the given verifying key.
pub fn verify_signature(
    verifying: &VerifyingKey,
    payload: &[u8],
    signature: &Signature,
) -> Result<(), KeyError> {
    verifying
        .verify(payload, signature)
        .map_err(|err| KeyError::Decode(err.to_string()))
}

/// Verifies `signature_b64` over `payload` for the identity `public_key_b64`.
///
/// The identity is either a plain Ed25519 key or a hybrid Ed25519 + ML-DSA-87
/// key; a hybrid identity requires both component signatures. The process
/// signature policy (`PH_SIGNATURE_POLICY`) may refuse plain Ed25519.
pub fn verify_signature_base64(
    public_key_b64: &str,
    payload: &[u8],
    signature_b64: &str,
) -> Result<(), KeyError> {
    verify_signature_base64_with_policy(public_key_b64, payload, signature_b64, signature_policy())
}

/// [`verify_signature_base64`] under an explicit signature policy.
pub fn verify_signature_base64_with_policy(
    public_key_b64: &str,
    payload: &[u8],
    signature_b64: &str,
    policy: SignaturePolicy,
) -> Result<(), KeyError> {
    let identity = PublicIdentity::from_base64(public_key_b64)?;
    identity.verify_with_policy(payload, signature_b64, policy)
}

// ---------------------------------------------------------------------------
// Post-quantum signatures: hybrid Ed25519 + ML-DSA-87 identities.
//
// A hybrid identity is the 32-byte Ed25519 key followed by the 2592-byte
// ML-DSA-87 (FIPS 204) key. Because the ML-DSA-87 key is part of the identity
// string that validator sets, stake maps and admission lists already hold, a
// forged Ed25519 signature alone never authenticates a hybrid identity. The
// libp2p peer ID stays derived from the Ed25519 component.
//
// A hybrid signature is the Ed25519 signature over HYBRID_DOMAIN || payload,
// followed by the ML-DSA-87 signature over payload with context ML_DSA_CONTEXT.
// The Ed25519 component is domain-separated, so neither component is a valid
// plain signature. The ML-DSA-87 key is derived from the same secret seed with
// a separate domain, so existing key files and seeds keep working.
// ---------------------------------------------------------------------------

/// Encoded ML-DSA-87 public key length (FIPS 204).
pub const ML_DSA_87_PUBLIC_KEY_BYTES: usize = 2592;
/// Encoded ML-DSA-87 signature length (FIPS 204).
pub const ML_DSA_87_SIGNATURE_BYTES: usize = 4627;
/// Hybrid identity length: Ed25519 key then ML-DSA-87 key.
pub const HYBRID_PUBLIC_KEY_BYTES: usize = 32 + ML_DSA_87_PUBLIC_KEY_BYTES;
/// Hybrid signature length: Ed25519 signature then ML-DSA-87 signature.
pub const HYBRID_SIGNATURE_BYTES: usize = 64 + ML_DSA_87_SIGNATURE_BYTES;
/// Domain prefix for the Ed25519 component of a hybrid signature.
pub const HYBRID_DOMAIN: &[u8] = b"power_house:hybrid-signature:v1\0";
/// ML-DSA-87 context string for the post-quantum component.
pub const ML_DSA_CONTEXT: &[u8] = b"power_house:ml-dsa-87:v1";
const ML_DSA_SEED_DOMAIN: &[u8] = b"power_house:ml-dsa-87:seed:v1\0";

/// Which signature a node produces and which identity it publishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigningAlgorithm {
    /// Plain Ed25519 (pre-migration identity).
    Ed25519,
    /// Hybrid Ed25519 + ML-DSA-87.
    Hybrid,
}

/// Which identities and signatures a node accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignaturePolicy {
    /// Accept plain Ed25519 and hybrid identities (migration period).
    Ed25519OrHybrid,
    /// Accept only hybrid identities; plain Ed25519 is refused.
    HybridRequired,
}

impl SigningAlgorithm {
    /// Parses `ed25519` or `hybrid` (also `ml-dsa-87`).
    pub fn parse(value: &str) -> Result<Self, KeyError> {
        match value.trim() {
            "ed25519" => Ok(Self::Ed25519),
            "hybrid" | "ml-dsa-87" | "ed25519+ml-dsa-87" => Ok(Self::Hybrid),
            other => Err(KeyError::Decode(format!(
                "unknown signing algorithm {other:?}"
            ))),
        }
    }
}

impl SignaturePolicy {
    /// Parses `any` / `ed25519-or-hybrid` or `hybrid` / `ml-dsa-87`.
    pub fn parse(value: &str) -> Result<Self, KeyError> {
        match value.trim() {
            "any" | "ed25519-or-hybrid" => Ok(Self::Ed25519OrHybrid),
            "hybrid" | "ml-dsa-87" | "hybrid-required" => Ok(Self::HybridRequired),
            other => Err(KeyError::Decode(format!(
                "unknown signature policy {other:?}"
            ))),
        }
    }
}

fn env_setting<T>(name: &str, parse: fn(&str) -> Result<T, KeyError>, default: T) -> T {
    match std::env::var(name) {
        Ok(value) if !value.trim().is_empty() => match parse(&value) {
            Ok(parsed) => parsed,
            // A misconfigured security setting must not silently weaken the node.
            Err(err) => panic!("{name}: {err}"),
        },
        _ => default,
    }
}

/// Process signing algorithm from `PH_SIGNING_ALGORITHM` (default `ed25519`).
pub fn signing_algorithm() -> SigningAlgorithm {
    static VALUE: std::sync::OnceLock<SigningAlgorithm> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        env_setting(
            "PH_SIGNING_ALGORITHM",
            SigningAlgorithm::parse,
            SigningAlgorithm::Ed25519,
        )
    })
}

/// Process signature policy from `PH_SIGNATURE_POLICY` (default `ed25519-or-hybrid`).
pub fn signature_policy() -> SignaturePolicy {
    static VALUE: std::sync::OnceLock<SignaturePolicy> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        env_setting(
            "PH_SIGNATURE_POLICY",
            SignaturePolicy::parse,
            SignaturePolicy::Ed25519OrHybrid,
        )
    })
}

type MlDsaSigningKey = ml_dsa::SigningKey<ml_dsa::MlDsa87>;
type MlDsaVerifyingKey = ml_dsa::VerifyingKey<ml_dsa::MlDsa87>;

/// ML-DSA-87 key derived from an Ed25519 secret seed with a separate domain.
pub fn ml_dsa_signing_key(signing: &SigningKey) -> MlDsaSigningKey {
    let mut hasher = Sha512::new();
    hasher.update(ML_DSA_SEED_DOMAIN);
    hasher.update(signing.to_bytes());
    let digest = hasher.finalize();
    let mut seed = ml_dsa::Seed::default();
    seed.copy_from_slice(&digest[..32]);
    MlDsaSigningKey::from_seed(&seed)
}

fn ml_dsa_public_bytes(key: &MlDsaSigningKey) -> Vec<u8> {
    use ml_dsa::signature::Keypair;
    key.verifying_key().encode().to_vec()
}

/// Public identity: plain Ed25519 or hybrid Ed25519 + ML-DSA-87.
#[derive(Clone)]
pub struct PublicIdentity {
    /// Ed25519 component; also the libp2p identity.
    pub ed25519: VerifyingKey,
    ml_dsa: Option<Box<(Vec<u8>, MlDsaVerifyingKey)>>,
}

impl fmt::Debug for PublicIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PublicIdentity")
            .field("ed25519", &self.ed25519)
            .field("hybrid", &self.is_hybrid())
            .finish()
    }
}

impl PartialEq for PublicIdentity {
    fn eq(&self, other: &Self) -> bool {
        self.to_bytes() == other.to_bytes()
    }
}
impl Eq for PublicIdentity {}
impl std::hash::Hash for PublicIdentity {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.to_bytes().hash(state)
    }
}

impl From<VerifyingKey> for PublicIdentity {
    fn from(ed25519: VerifyingKey) -> Self {
        Self {
            ed25519,
            ml_dsa: None,
        }
    }
}

impl PublicIdentity {
    /// Identity of `signing` under `algorithm`.
    pub fn of(signing: &SigningKey, algorithm: SigningAlgorithm) -> Self {
        let ed25519 = signing.verifying_key();
        match algorithm {
            SigningAlgorithm::Ed25519 => Self::from(ed25519),
            SigningAlgorithm::Hybrid => {
                let key = ml_dsa_signing_key(signing);
                let bytes = ml_dsa_public_bytes(&key);
                let verifying = decode_ml_dsa_public(&bytes).expect("own ML-DSA-87 key encodes");
                Self {
                    ed25519,
                    ml_dsa: Some(Box::new((bytes, verifying))),
                }
            }
        }
    }

    /// True when the identity carries an ML-DSA-87 key.
    pub fn is_hybrid(&self) -> bool {
        self.ml_dsa.is_some()
    }

    /// Canonical identity bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.ed25519.to_bytes().to_vec();
        if let Some(pq) = &self.ml_dsa {
            out.extend_from_slice(&pq.0);
        }
        out
    }

    /// Canonical base64 identity string.
    pub fn to_base64(&self) -> String {
        BASE64.encode(self.to_bytes())
    }

    /// Decodes a plain (32-byte) or hybrid (2624-byte) identity.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, KeyError> {
        match bytes.len() {
            32 => Ok(Self::from(
                VerifyingKey::try_from(bytes).map_err(|err| KeyError::Decode(err.to_string()))?,
            )),
            HYBRID_PUBLIC_KEY_BYTES => {
                let ed25519 = VerifyingKey::try_from(&bytes[..32])
                    .map_err(|err| KeyError::Decode(err.to_string()))?;
                let pq = bytes[32..].to_vec();
                let verifying = decode_ml_dsa_public(&pq)?;
                Ok(Self {
                    ed25519,
                    ml_dsa: Some(Box::new((pq, verifying))),
                })
            }
            other => Err(KeyError::InvalidLength(other)),
        }
    }

    /// Decodes a base64 identity.
    pub fn from_base64(input: &str) -> Result<Self, KeyError> {
        let bytes = BASE64
            .decode(input)
            .map_err(|err| KeyError::Decode(err.to_string()))?;
        Self::from_bytes(&bytes)
    }

    /// Verifies a base64 signature under the process policy.
    pub fn verify(&self, payload: &[u8], signature_b64: &str) -> Result<(), KeyError> {
        self.verify_with_policy(payload, signature_b64, signature_policy())
    }

    /// Verifies a base64 signature under `policy`.
    pub fn verify_with_policy(
        &self,
        payload: &[u8],
        signature_b64: &str,
        policy: SignaturePolicy,
    ) -> Result<(), KeyError> {
        let bytes = BASE64
            .decode(signature_b64)
            .map_err(|err| KeyError::Decode(err.to_string()))?;
        self.verify_bytes_with_policy(payload, &bytes, policy)
    }

    /// Verifies a base64 signature under the process policy, using strict
    /// Ed25519 verification for plain identities (as governance requires).
    pub fn verify_strict(&self, payload: &[u8], signature_b64: &str) -> Result<(), KeyError> {
        let bytes = BASE64
            .decode(signature_b64)
            .map_err(|err| KeyError::Decode(err.to_string()))?;
        self.verify_inner(payload, &bytes, signature_policy(), true)
    }

    /// Verifies raw signature bytes under `policy`.
    pub fn verify_bytes_with_policy(
        &self,
        payload: &[u8],
        signature: &[u8],
        policy: SignaturePolicy,
    ) -> Result<(), KeyError> {
        self.verify_inner(payload, signature, policy, false)
    }

    fn verify_inner(
        &self,
        payload: &[u8],
        signature: &[u8],
        policy: SignaturePolicy,
        strict: bool,
    ) -> Result<(), KeyError> {
        match &self.ml_dsa {
            None => {
                if policy == SignaturePolicy::HybridRequired {
                    return Err(KeyError::Decode(
                        "signature policy requires a hybrid ML-DSA-87 identity".to_string(),
                    ));
                }
                let signature = Signature::from_slice(signature)
                    .map_err(|err| KeyError::Decode(err.to_string()))?;
                if strict {
                    return self
                        .ed25519
                        .verify_strict(payload, &signature)
                        .map_err(|err| KeyError::Decode(err.to_string()));
                }
                // Unchanged pre-migration acceptance rule for plain identities.
                verify_signature(&self.ed25519, payload, &signature)
            }
            Some(pq) => {
                if signature.len() != HYBRID_SIGNATURE_BYTES {
                    return Err(KeyError::InvalidLength(signature.len()));
                }
                let classical = Signature::from_slice(&signature[..64])
                    .map_err(|err| KeyError::Decode(err.to_string()))?;
                let mut message = Vec::with_capacity(HYBRID_DOMAIN.len() + payload.len());
                message.extend_from_slice(HYBRID_DOMAIN);
                message.extend_from_slice(payload);
                self.ed25519
                    .verify_strict(&message, &classical)
                    .map_err(|err| KeyError::Decode(err.to_string()))?;
                let encoded =
                    ml_dsa::EncodedSignature::<ml_dsa::MlDsa87>::try_from(&signature[64..])
                        .map_err(|_| KeyError::InvalidLength(signature.len()))?;
                let post_quantum = ml_dsa::Signature::<ml_dsa::MlDsa87>::decode(&encoded)
                    .ok_or_else(|| KeyError::Decode("malformed ML-DSA-87 signature".to_string()))?;
                if pq
                    .1
                    .verify_with_context(payload, ML_DSA_CONTEXT, &post_quantum)
                {
                    Ok(())
                } else {
                    Err(KeyError::Decode(
                        "ML-DSA-87 signature verification failed".to_string(),
                    ))
                }
            }
        }
    }
}

fn decode_ml_dsa_public(bytes: &[u8]) -> Result<MlDsaVerifyingKey, KeyError> {
    let encoded = ml_dsa::EncodedVerifyingKey::<ml_dsa::MlDsa87>::try_from(bytes)
        .map_err(|_| KeyError::InvalidLength(bytes.len()))?;
    Ok(MlDsaVerifyingKey::decode(&encoded))
}

/// Signs `payload` as `algorithm`; returns raw signature bytes.
pub fn sign_bytes_with(
    signing: &SigningKey,
    algorithm: SigningAlgorithm,
    payload: &[u8],
) -> Vec<u8> {
    match algorithm {
        SigningAlgorithm::Ed25519 => signing.sign(payload).to_bytes().to_vec(),
        SigningAlgorithm::Hybrid => {
            let mut message = Vec::with_capacity(HYBRID_DOMAIN.len() + payload.len());
            message.extend_from_slice(HYBRID_DOMAIN);
            message.extend_from_slice(payload);
            let mut out = signing.sign(&message).to_bytes().to_vec();
            let key = ml_dsa_signing_key(signing);
            let signature = key
                .expanded_key()
                .sign_deterministic(payload, ML_DSA_CONTEXT)
                .expect("context is shorter than 256 bytes");
            out.extend_from_slice(&signature.encode());
            out
        }
    }
}

/// Signs `payload` with the process signing algorithm; returns base64.
pub fn sign_base64(signing: &SigningKey, payload: &[u8]) -> String {
    BASE64.encode(sign_bytes_with(signing, signing_algorithm(), payload))
}

/// Public identity string of `signing` under the process signing algorithm.
pub fn identity_base64(signing: &SigningKey) -> String {
    PublicIdentity::of(signing, signing_algorithm()).to_base64()
}

impl KeyMaterial {
    /// Public identity string under the process signing algorithm.
    pub fn identity_base64(&self) -> String {
        identity_base64(&self.signing)
    }

    /// Signature over `payload` under the process signing algorithm, base64.
    pub fn sign_base64(&self, payload: &[u8]) -> String {
        sign_base64(&self.signing, payload)
    }
}

#[cfg(test)]
mod post_quantum_tests {
    use super::*;

    fn key(seed: &str) -> SigningKey {
        load_or_derive_keypair(&Ed25519KeySource::Seed(seed.to_string()))
            .unwrap()
            .signing
    }

    #[test]
    fn hybrid_round_trip_and_sizes() {
        let signing = key("pq-a");
        let identity = PublicIdentity::of(&signing, SigningAlgorithm::Hybrid);
        assert_eq!(identity.to_bytes().len(), HYBRID_PUBLIC_KEY_BYTES);
        let signature = sign_bytes_with(&signing, SigningAlgorithm::Hybrid, b"payload");
        assert_eq!(signature.len(), HYBRID_SIGNATURE_BYTES);
        let encoded = BASE64.encode(&signature);
        let identity_b64 = identity.to_base64();
        for policy in [
            SignaturePolicy::Ed25519OrHybrid,
            SignaturePolicy::HybridRequired,
        ] {
            verify_signature_base64_with_policy(&identity_b64, b"payload", &encoded, policy)
                .unwrap();
        }
        assert_eq!(
            PublicIdentity::from_base64(&identity_b64).unwrap(),
            identity
        );
        // Deterministic: the same key and payload give the same signature.
        assert_eq!(
            signature,
            sign_bytes_with(&signing, SigningAlgorithm::Hybrid, b"payload")
        );
    }

    #[test]
    fn hybrid_rejects_wrong_payload_and_each_tampered_component() {
        let signing = key("pq-b");
        let identity = PublicIdentity::of(&signing, SigningAlgorithm::Hybrid).to_base64();
        let signature = sign_bytes_with(&signing, SigningAlgorithm::Hybrid, b"payload");
        let any = SignaturePolicy::Ed25519OrHybrid;
        assert!(verify_signature_base64_with_policy(
            &identity,
            b"other",
            &BASE64.encode(&signature),
            any
        )
        .is_err());
        for index in [0usize, 63, 64, 64 + 2000, HYBRID_SIGNATURE_BYTES - 1] {
            let mut changed = signature.clone();
            changed[index] ^= 1;
            assert!(
                verify_signature_base64_with_policy(
                    &identity,
                    b"payload",
                    &BASE64.encode(&changed),
                    any
                )
                .is_err(),
                "tampered byte {index} accepted"
            );
        }
        // The Ed25519 component alone is not a plain signature, and a plain
        // signature does not authenticate the hybrid identity.
        let plain_identity = PublicIdentity::of(&signing, SigningAlgorithm::Ed25519).to_base64();
        assert!(verify_signature_base64_with_policy(
            &plain_identity,
            b"payload",
            &BASE64.encode(&signature[..64]),
            any
        )
        .is_err());
        let plain = sign_bytes_with(&signing, SigningAlgorithm::Ed25519, b"payload");
        assert!(verify_signature_base64_with_policy(
            &identity,
            b"payload",
            &BASE64.encode(&plain),
            any
        )
        .is_err());
    }

    #[test]
    fn identity_binds_the_ml_dsa_key() {
        let a = key("pq-c");
        let b = key("pq-d");
        let identity_a = PublicIdentity::of(&a, SigningAlgorithm::Hybrid);
        // Ed25519 component of A with the ML-DSA-87 key of B is a different identity
        // and A's signature does not verify under it.
        let mut mixed = identity_a.to_bytes();
        mixed[32..]
            .copy_from_slice(&PublicIdentity::of(&b, SigningAlgorithm::Hybrid).to_bytes()[32..]);
        let signature = BASE64.encode(sign_bytes_with(&a, SigningAlgorithm::Hybrid, b"m"));
        assert!(verify_signature_base64_with_policy(
            &BASE64.encode(&mixed),
            b"m",
            &signature,
            SignaturePolicy::Ed25519OrHybrid
        )
        .is_err());
    }

    #[test]
    fn policy_refuses_plain_ed25519_when_hybrid_required() {
        let signing = key("pq-e");
        let identity = PublicIdentity::of(&signing, SigningAlgorithm::Ed25519).to_base64();
        let signature = BASE64.encode(sign_bytes_with(&signing, SigningAlgorithm::Ed25519, b"m"));
        verify_signature_base64_with_policy(
            &identity,
            b"m",
            &signature,
            SignaturePolicy::Ed25519OrHybrid,
        )
        .unwrap();
        assert!(verify_signature_base64_with_policy(
            &identity,
            b"m",
            &signature,
            SignaturePolicy::HybridRequired
        )
        .is_err());
    }

    #[test]
    fn hybrid_identity_keeps_the_ed25519_peer_component() {
        let signing = key("pq-f");
        let identity = PublicIdentity::of(&signing, SigningAlgorithm::Hybrid);
        assert_eq!(identity.ed25519, signing.verifying_key());
        assert_eq!(
            decode_public_key_base64(&identity.to_base64()).unwrap(),
            signing.verifying_key()
        );
    }

    #[test]
    fn settings_parse() {
        assert_eq!(
            SigningAlgorithm::parse("hybrid").unwrap(),
            SigningAlgorithm::Hybrid
        );
        assert_eq!(
            SignaturePolicy::parse("ml-dsa-87").unwrap(),
            SignaturePolicy::HybridRequired
        );
        assert!(SigningAlgorithm::parse("rsa").is_err());
        assert!(SignaturePolicy::parse("").is_err());
    }
}
