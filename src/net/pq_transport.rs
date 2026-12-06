#![cfg(feature = "net")]
//! Post-quantum key establishment for peer connections.
//!
//! After the libp2p Noise XX handshake authenticates both peers, the dialer
//! sends a fresh ML-KEM-1024 (FIPS 203) encapsulation key through the Noise
//! channel and the listener answers with a ciphertext. Both sides derive two
//! AES-256-GCM keys (one per direction) with HKDF-SHA-384 over the ML-KEM
//! shared secret, the exchanged key and ciphertext, and both peer IDs. All
//! later bytes are framed, sealed with those keys and then carried inside the
//! Noise channel. A recorded session therefore stays confidential unless both
//! X25519 (Noise) and ML-KEM-1024 are broken.
//!
//! Peer authentication remains the Ed25519 libp2p identity verified by Noise;
//! application messages are authenticated separately by hybrid ML-DSA-87
//! signatures (see `sign.rs`).
//!
//! The layer is negotiated as its own protocol, offered before plain
//! `/noise`. Under `PH_TRANSPORT_POLICY=ml-kem-1024` only the post-quantum
//! protocol is offered, so peers that cannot run it, or an attacker removing
//! it from negotiation, cannot fall back to plain Noise.

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use futures::{future::BoxFuture, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, FutureExt};
use hkdf::Hkdf;
use libp2p::{
    core::upgrade::{InboundConnectionUpgrade, OutboundConnectionUpgrade, UpgradeInfo},
    identity, noise, PeerId,
};
use ml_kem::{
    array::Array, kem::Decapsulate, Ciphertext, DecapsulationKey, EncapsulationKey, KeyExport,
    MlKem1024,
};
use rand_core::{OsRng, RngCore};
use sha2::Sha384;
use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};

/// Negotiated protocol name of the ML-KEM-1024 layer over Noise.
pub const PROTOCOL_PQ: &str = "/power-house/noise-mlkem1024/1.0.0";
/// Plain libp2p Noise.
pub const PROTOCOL_NOISE: &str = "/noise";
/// Encoded ML-KEM-1024 encapsulation key length.
pub const ENCAPSULATION_KEY_BYTES: usize = 1568;
/// Encoded ML-KEM-1024 ciphertext length.
pub const CIPHERTEXT_BYTES: usize = 1568;
const VERSION: u8 = 1;
const KDF_SALT: &[u8] = b"power_house:noise-mlkem1024:v1";
const PROLOGUE: &[u8] = b"power_house:noise-mlkem1024:v1";
/// Largest plaintext carried in one sealed frame.
pub const MAX_FRAME_PLAINTEXT: usize = 16 * 1024;
const TAG_BYTES: usize = 16;

/// Which transport security protocols a node offers and accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportPolicy {
    /// Offer ML-KEM-1024 first and accept plain Noise (migration period).
    PreferMlKem,
    /// Offer and accept only the ML-KEM-1024 layer.
    MlKemRequired,
}

impl TransportPolicy {
    /// Parses `prefer-ml-kem` (default) or `ml-kem-1024` / `required`.
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim() {
            "" | "prefer-ml-kem" | "hybrid" => Ok(Self::PreferMlKem),
            "ml-kem-1024" | "required" | "pq-required" => Ok(Self::MlKemRequired),
            other => Err(format!("unknown transport policy {other:?}")),
        }
    }

    /// Policy from `PH_TRANSPORT_POLICY`. A malformed value is an error, not a fallback.
    pub fn from_env() -> Result<Self, String> {
        Self::parse(&std::env::var("PH_TRANSPORT_POLICY").unwrap_or_default())
    }
}

/// Security upgrade: Noise, then (when negotiated) the ML-KEM-1024 layer.
#[derive(Clone)]
pub struct Config {
    local: PeerId,
    plain: noise::Config,
    pq: noise::Config,
    policy: TransportPolicy,
}

impl Config {
    /// Builds the upgrade for `identity` under `policy`.
    pub fn new(
        identity: &identity::Keypair,
        policy: TransportPolicy,
    ) -> Result<Self, noise::Error> {
        Ok(Self {
            local: identity.public().to_peer_id(),
            plain: noise::Config::new(identity)?,
            // The prologue binds the Noise handshake to the post-quantum protocol choice.
            pq: noise::Config::new(identity)?.with_prologue(PROLOGUE.to_vec()),
            policy,
        })
    }
}

impl UpgradeInfo for Config {
    type Info = &'static str;
    type InfoIter = std::vec::IntoIter<&'static str>;

    fn protocol_info(&self) -> Self::InfoIter {
        match self.policy {
            TransportPolicy::PreferMlKem => vec![PROTOCOL_PQ, PROTOCOL_NOISE].into_iter(),
            TransportPolicy::MlKemRequired => vec![PROTOCOL_PQ].into_iter(),
        }
    }
}

fn io_error(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// Errors from the security upgrade.
#[derive(Debug)]
pub enum Error {
    /// Noise handshake failure.
    Noise(noise::Error),
    /// Post-quantum exchange failure.
    Io(io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Noise(err) => write!(f, "noise: {err}"),
            Self::Io(err) => write!(f, "ML-KEM-1024 exchange: {err}"),
        }
    }
}

impl std::error::Error for Error {}

struct Keys {
    send: Aes256Gcm,
    receive: Aes256Gcm,
}

fn derive(
    shared: &[u8],
    encapsulation_key: &[u8],
    ciphertext: &[u8],
    initiator: &PeerId,
    responder: &PeerId,
    is_initiator: bool,
) -> Keys {
    let mut info = Vec::with_capacity(encapsulation_key.len() + ciphertext.len() + 96);
    info.extend_from_slice(encapsulation_key);
    info.extend_from_slice(ciphertext);
    for peer in [initiator, responder] {
        let bytes = peer.to_bytes();
        info.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
        info.extend_from_slice(&bytes);
    }
    let mut okm = [0u8; 64];
    Hkdf::<Sha384>::new(Some(KDF_SALT), shared)
        .expand(&info, &mut okm)
        .expect("64 bytes is a valid HKDF-SHA-384 length");
    let to_responder = Aes256Gcm::new_from_slice(&okm[..32]).expect("32-byte key");
    let to_initiator = Aes256Gcm::new_from_slice(&okm[32..]).expect("32-byte key");
    okm.iter_mut().for_each(|byte| *byte = 0);
    if is_initiator {
        Keys {
            send: to_responder,
            receive: to_initiator,
        }
    } else {
        Keys {
            send: to_initiator,
            receive: to_responder,
        }
    }
}

async fn initiate<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    local: &PeerId,
    remote: &PeerId,
) -> io::Result<Keys> {
    let mut seed = Array::default();
    OsRng.fill_bytes(&mut seed);
    let decapsulation = DecapsulationKey::<MlKem1024>::from_seed(seed);
    let encapsulation_key = decapsulation.encapsulation_key().to_bytes();
    let mut message = Vec::with_capacity(1 + ENCAPSULATION_KEY_BYTES);
    message.push(VERSION);
    message.extend_from_slice(&encapsulation_key);
    stream.write_all(&message).await?;
    stream.flush().await?;
    let mut reply = [0u8; 1 + CIPHERTEXT_BYTES];
    stream.read_exact(&mut reply).await?;
    if reply[0] != VERSION {
        return Err(io_error("unsupported ML-KEM layer version"));
    }
    let ciphertext = Ciphertext::<MlKem1024>::try_from(&reply[1..])
        .map_err(|_| io_error("malformed ML-KEM-1024 ciphertext"))?;
    let shared = decapsulation.decapsulate(&ciphertext);
    Ok(derive(
        &shared,
        &encapsulation_key,
        &reply[1..],
        local,
        remote,
        true,
    ))
}

async fn respond<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    local: &PeerId,
    remote: &PeerId,
) -> io::Result<Keys> {
    let mut message = [0u8; 1 + ENCAPSULATION_KEY_BYTES];
    stream.read_exact(&mut message).await?;
    if message[0] != VERSION {
        return Err(io_error("unsupported ML-KEM layer version"));
    }
    let key =
        Array::try_from(&message[1..]).map_err(|_| io_error("malformed encapsulation key"))?;
    // FIPS 203 input check (modulus check) happens in `new`.
    let encapsulation = EncapsulationKey::<MlKem1024>::new(&key)
        .map_err(|_| io_error("invalid ML-KEM-1024 encapsulation key"))?;
    let mut m = Array::default();
    OsRng.fill_bytes(&mut m);
    let (ciphertext, shared) = encapsulation.encapsulate_deterministic(&m);
    m.iter_mut().for_each(|byte| *byte = 0);
    let mut reply = Vec::with_capacity(1 + CIPHERTEXT_BYTES);
    reply.push(VERSION);
    reply.extend_from_slice(&ciphertext);
    stream.write_all(&reply).await?;
    stream.flush().await?;
    Ok(derive(
        &shared,
        &message[1..],
        &ciphertext,
        remote,
        local,
        false,
    ))
}

impl<T> InboundConnectionUpgrade<T> for Config
where
    T: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    type Output = (PeerId, Output<noise::Output<T>>);
    type Error = Error;
    type Future = BoxFuture<'static, Result<Self::Output, Self::Error>>;

    fn upgrade_inbound(self, socket: T, info: Self::Info) -> Self::Future {
        async move {
            if info == PROTOCOL_PQ {
                let (remote, mut stream) = self
                    .pq
                    .upgrade_inbound(socket, PROTOCOL_NOISE)
                    .await
                    .map_err(Error::Noise)?;
                let keys = respond(&mut stream, &self.local, &remote)
                    .await
                    .map_err(Error::Io)?;
                Ok((remote, Output::sealed(stream, keys)))
            } else if self.policy == TransportPolicy::PreferMlKem {
                let (remote, stream) = self
                    .plain
                    .upgrade_inbound(socket, PROTOCOL_NOISE)
                    .await
                    .map_err(Error::Noise)?;
                Ok((remote, Output::plain(stream)))
            } else {
                Err(Error::Io(io_error(
                    "plain Noise refused by transport policy",
                )))
            }
        }
        .boxed()
    }
}

impl<T> OutboundConnectionUpgrade<T> for Config
where
    T: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    type Output = (PeerId, Output<noise::Output<T>>);
    type Error = Error;
    type Future = BoxFuture<'static, Result<Self::Output, Self::Error>>;

    fn upgrade_outbound(self, socket: T, info: Self::Info) -> Self::Future {
        async move {
            if info == PROTOCOL_PQ {
                let (remote, mut stream) = self
                    .pq
                    .upgrade_outbound(socket, PROTOCOL_NOISE)
                    .await
                    .map_err(Error::Noise)?;
                let keys = initiate(&mut stream, &self.local, &remote)
                    .await
                    .map_err(Error::Io)?;
                Ok((remote, Output::sealed(stream, keys)))
            } else if self.policy == TransportPolicy::PreferMlKem {
                let (remote, stream) = self
                    .plain
                    .upgrade_outbound(socket, PROTOCOL_NOISE)
                    .await
                    .map_err(Error::Noise)?;
                Ok((remote, Output::plain(stream)))
            } else {
                Err(Error::Io(io_error(
                    "plain Noise refused by transport policy",
                )))
            }
        }
        .boxed()
    }
}

struct Sealing {
    keys: Keys,
    send_counter: u64,
    receive_counter: u64,
    /// Sealed bytes not yet accepted by the inner stream.
    pending: Vec<u8>,
    pending_offset: usize,
    /// Raw bytes of the frame being received.
    incoming: Vec<u8>,
    /// Opened plaintext not yet returned to the reader.
    plaintext: Vec<u8>,
    plaintext_offset: usize,
}

fn nonce(counter: u64) -> [u8; 12] {
    let mut out = [0u8; 12];
    out[4..].copy_from_slice(&counter.to_be_bytes());
    out
}

/// Secured stream: sealed frames inside Noise, or plain Noise when negotiated.
pub struct Output<S> {
    inner: S,
    sealing: Option<Box<Sealing>>,
}

impl<S> Output<S> {
    fn plain(inner: S) -> Self {
        Self {
            inner,
            sealing: None,
        }
    }

    fn sealed(inner: S, keys: Keys) -> Self {
        Self {
            inner,
            sealing: Some(Box::new(Sealing {
                keys,
                send_counter: 0,
                receive_counter: 0,
                pending: Vec::new(),
                pending_offset: 0,
                incoming: Vec::new(),
                plaintext: Vec::new(),
                plaintext_offset: 0,
            })),
        }
    }

    /// True when the ML-KEM-1024 layer is active on this connection.
    pub fn is_post_quantum(&self) -> bool {
        self.sealing.is_some()
    }
}

impl<S: AsyncWrite + Unpin> Output<S> {
    fn drain(inner: &mut S, sealing: &mut Sealing, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        while sealing.pending_offset < sealing.pending.len() {
            match Pin::new(&mut *inner).poll_write(cx, &sealing.pending[sealing.pending_offset..]) {
                Poll::Ready(Ok(0)) => {
                    return Poll::Ready(Err(io::ErrorKind::WriteZero.into()));
                }
                Poll::Ready(Ok(written)) => sealing.pending_offset += written,
                Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
                Poll::Pending => return Poll::Pending,
            }
        }
        sealing.pending.clear();
        sealing.pending_offset = 0;
        Poll::Ready(Ok(()))
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Output<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let Some(sealing) = this.sealing.as_deref_mut() else {
            return Pin::new(&mut this.inner).poll_write(cx, buf);
        };
        if buf.is_empty() {
            return Poll::Ready(Ok(0));
        }
        match Self::drain(&mut this.inner, sealing, cx) {
            Poll::Ready(Ok(())) => {}
            Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
            Poll::Pending => return Poll::Pending,
        }
        let take = buf.len().min(MAX_FRAME_PLAINTEXT);
        let counter = sealing.send_counter;
        sealing.send_counter = counter
            .checked_add(1)
            .ok_or_else(|| io_error("send nonce space exhausted"))?;
        let sealed = sealing
            .keys
            .send
            .encrypt(Nonce::from_slice(&nonce(counter)), &buf[..take])
            .map_err(|_| io_error("frame sealing failed"))?;
        sealing
            .pending
            .extend_from_slice(&(sealed.len() as u16).to_be_bytes());
        sealing.pending.extend_from_slice(&sealed);
        // Opportunistically hand the frame to the inner stream; the bytes are
        // already accepted, so a Pending here is completed by the next call or flush.
        if let Poll::Ready(Err(err)) = Self::drain(&mut this.inner, sealing, cx) {
            return Poll::Ready(Err(err));
        }
        Poll::Ready(Ok(take))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if let Some(sealing) = this.sealing.as_deref_mut() {
            match Self::drain(&mut this.inner, sealing, cx) {
                Poll::Ready(Ok(())) => {}
                other => return other,
            }
        }
        Pin::new(&mut this.inner).poll_flush(cx)
    }

    fn poll_close(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if let Some(sealing) = this.sealing.as_deref_mut() {
            match Self::drain(&mut this.inner, sealing, cx) {
                Poll::Ready(Ok(())) => {}
                other => return other,
            }
        }
        Pin::new(&mut this.inner).poll_close(cx)
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Output<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let Some(sealing) = this.sealing.as_deref_mut() else {
            return Pin::new(&mut this.inner).poll_read(cx, buf);
        };
        loop {
            if sealing.plaintext_offset < sealing.plaintext.len() {
                let available = &sealing.plaintext[sealing.plaintext_offset..];
                let take = available.len().min(buf.len());
                buf[..take].copy_from_slice(&available[..take]);
                sealing.plaintext_offset += take;
                return Poll::Ready(Ok(take));
            }
            // Need a complete frame: 2-byte length then sealed bytes.
            let wanted = if sealing.incoming.len() < 2 {
                2
            } else {
                let length =
                    u16::from_be_bytes([sealing.incoming[0], sealing.incoming[1]]) as usize;
                if !(TAG_BYTES + 1..=MAX_FRAME_PLAINTEXT + TAG_BYTES).contains(&length) {
                    return Poll::Ready(Err(io_error("invalid sealed frame length")));
                }
                2 + length
            };
            if sealing.incoming.len() == wanted && wanted > 2 {
                let counter = sealing.receive_counter;
                sealing.receive_counter = counter
                    .checked_add(1)
                    .ok_or_else(|| io_error("receive nonce space exhausted"))?;
                let opened = sealing
                    .keys
                    .receive
                    .decrypt(Nonce::from_slice(&nonce(counter)), &sealing.incoming[2..])
                    .map_err(|_| io_error("sealed frame authentication failed"))?;
                sealing.incoming.clear();
                sealing.plaintext = opened;
                sealing.plaintext_offset = 0;
                continue;
            }
            let start = sealing.incoming.len();
            sealing.incoming.resize(wanted, 0);
            match Pin::new(&mut this.inner).poll_read(cx, &mut sealing.incoming[start..]) {
                Poll::Ready(Ok(0)) => {
                    sealing.incoming.truncate(start);
                    if start == 0 {
                        return Poll::Ready(Ok(0));
                    }
                    return Poll::Ready(Err(io::ErrorKind::UnexpectedEof.into()));
                }
                Poll::Ready(Ok(read)) => sealing.incoming.truncate(start + read),
                Poll::Ready(Err(err)) => {
                    sealing.incoming.truncate(start);
                    return Poll::Ready(Err(err));
                }
                Poll::Pending => {
                    sealing.incoming.truncate(start);
                    return Poll::Pending;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use libp2p::tcp::tokio::TcpStream;

    async fn sockets() -> (TcpStream, TcpStream) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (dialed, accepted) =
            tokio::join!(tokio::net::TcpStream::connect(address), listener.accept());
        (TcpStream(dialed.unwrap()), TcpStream(accepted.unwrap().0))
    }

    type Secured = (PeerId, Output<noise::Output<TcpStream>>);

    async fn handshake(
        dialer: &Config,
        listener: &Config,
        protocol: &'static str,
    ) -> (Result<Secured, Error>, Result<Secured, Error>) {
        let (a, b) = sockets().await;
        tokio::join!(
            dialer.clone().upgrade_outbound(a, protocol),
            listener.clone().upgrade_inbound(b, protocol)
        )
    }

    fn config(policy: TransportPolicy) -> (identity::Keypair, Config) {
        let key = identity::Keypair::generate_ed25519();
        let config = Config::new(&key, policy).unwrap();
        (key, config)
    }

    #[tokio::test]
    async fn ml_kem_layer_carries_large_bidirectional_traffic() {
        let (dialer_key, dialer) = config(TransportPolicy::PreferMlKem);
        let (listener_key, listener) = config(TransportPolicy::PreferMlKem);
        let (outbound, inbound) = handshake(&dialer, &listener, PROTOCOL_PQ).await;
        let (remote_of_dialer, mut a) = outbound.unwrap();
        let (remote_of_listener, mut b) = inbound.unwrap();
        assert_eq!(remote_of_dialer, listener_key.public().to_peer_id());
        assert_eq!(remote_of_listener, dialer_key.public().to_peer_id());
        assert!(a.is_post_quantum() && b.is_post_quantum());
        let message: Vec<u8> = (0..200_000u32).map(|i| (i * 7 + 3) as u8).collect();
        let reply = b"reply across the sealed channel".to_vec();
        let expected = message.clone();
        let sent = reply.clone();
        let writer = async move {
            a.write_all(&message).await.unwrap();
            a.flush().await.unwrap();
            let mut back = vec![0u8; sent.len()];
            a.read_exact(&mut back).await.unwrap();
            back
        };
        let reader = async move {
            let mut received = vec![0u8; expected.len()];
            b.read_exact(&mut received).await.unwrap();
            b.write_all(&reply).await.unwrap();
            b.flush().await.unwrap();
            received
        };
        let (back, received) = tokio::join!(writer, reader);
        assert_eq!(back, b"reply across the sealed channel");
        assert_eq!(received.len(), 200_000);
        assert!(received
            .iter()
            .enumerate()
            .all(|(i, byte)| *byte == (i as u32 * 7 + 3) as u8));
    }

    #[tokio::test]
    async fn plain_noise_is_accepted_only_when_policy_allows() {
        let (_, prefer) = config(TransportPolicy::PreferMlKem);
        let (_, other) = config(TransportPolicy::PreferMlKem);
        let (outbound, inbound) = handshake(&prefer, &other, PROTOCOL_NOISE).await;
        assert!(!outbound.unwrap().1.is_post_quantum());
        assert!(!inbound.unwrap().1.is_post_quantum());

        let (_, required) = config(TransportPolicy::MlKemRequired);
        assert_eq!(
            required.protocol_info().collect::<Vec<_>>(),
            vec![PROTOCOL_PQ]
        );
        assert_eq!(
            prefer.protocol_info().collect::<Vec<_>>(),
            vec![PROTOCOL_PQ, PROTOCOL_NOISE]
        );
        let (a, _b) = sockets().await;
        assert!(required
            .clone()
            .upgrade_outbound(a, PROTOCOL_NOISE)
            .await
            .is_err());
        let (_a, b) = sockets().await;
        assert!(required.upgrade_inbound(b, PROTOCOL_NOISE).await.is_err());
    }

    #[tokio::test]
    async fn sealed_frames_reject_tampering() {
        // Two endpoints with matching keys; flip one ciphertext byte in transit.
        let shared = [9u8; 32];
        let ek = [1u8; ENCAPSULATION_KEY_BYTES];
        let ct = [2u8; CIPHERTEXT_BYTES];
        let a_id = identity::Keypair::generate_ed25519().public().to_peer_id();
        let b_id = identity::Keypair::generate_ed25519().public().to_peer_id();
        let (x, y) = sockets().await;
        let mut sender = Output::sealed(x, derive(&shared, &ek, &ct, &a_id, &b_id, true));
        sender.write_all(b"authentic").await.unwrap();
        sender.flush().await.unwrap();
        let mut raw = y;
        let mut frame = vec![0u8; 2 + 9 + TAG_BYTES];
        raw.read_exact(&mut frame).await.unwrap();
        frame[5] ^= 1;
        let (p, q) = sockets().await;
        let mut relay = p;
        relay.write_all(&frame).await.unwrap();
        relay.flush().await.unwrap();
        let mut receiver = Output::sealed(q, derive(&shared, &ek, &ct, &a_id, &b_id, false));
        let mut out = [0u8; 9];
        let err = receiver.read_exact(&mut out).await.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn keys_depend_on_the_transcript_and_direction() {
        let a = identity::Keypair::generate_ed25519().public().to_peer_id();
        let b = identity::Keypair::generate_ed25519().public().to_peer_id();
        let seal = |keys: &Keys| {
            keys.send
                .encrypt(Nonce::from_slice(&nonce(0)), &b"x"[..])
                .unwrap()
        };
        let base = derive(&[1; 32], &[2; 4], &[3; 4], &a, &b, true);
        let responder = derive(&[1; 32], &[2; 4], &[3; 4], &a, &b, false);
        let other_ct = derive(&[1; 32], &[2; 4], &[4; 4], &a, &b, true);
        let swapped = derive(&[1; 32], &[2; 4], &[3; 4], &b, &a, true);
        assert_ne!(seal(&base), seal(&responder));
        assert_ne!(seal(&base), seal(&other_ct));
        assert_ne!(seal(&base), seal(&swapped));
        // The initiator's send key is the responder's receive key.
        let sealed = seal(&base);
        assert_eq!(
            responder
                .receive
                .decrypt(Nonce::from_slice(&nonce(0)), sealed.as_slice())
                .unwrap(),
            b"x"
        );
    }

    #[test]
    fn policy_parsing() {
        assert_eq!(
            TransportPolicy::parse("").unwrap(),
            TransportPolicy::PreferMlKem
        );
        assert_eq!(
            TransportPolicy::parse("ml-kem-1024").unwrap(),
            TransportPolicy::MlKemRequired
        );
        assert!(TransportPolicy::parse("x25519").is_err());
    }
}
