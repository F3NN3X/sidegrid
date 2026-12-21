//! A server on the user's own network often signs its own certificate, which nobody else vouches for. The user looks at its fingerprint
//! once and says yes. From then on only that certificate is taken, also when another one is good by every other rule. For a server
//! elsewhere the yes counts for nothing.
use super::{Fail, Net, Pinned, Reach, builder};
use rustls::client::Resumption;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, ClientConfig, DigitallySignedStruct, Error, SignatureScheme};
use rustls_platform_verifier::Verifier;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use url::Url;

/// As a fingerprint is written: how it was made, and its digits.
const HOW: &str = "sha256:";

fn fingerprint(certificate: &CertificateDer<'_>) -> String {
    let sum = Sha256::digest(certificate.as_ref());
    let digits: String = sum.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{HOW}{digits}")
}

/// Whether this is written as one.
pub fn is_fingerprint(text: &str) -> bool {
    let is_digit = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    text.strip_prefix(HOW)
        .is_some_and(|digits| digits.len() == 64 && digits.bytes().all(is_digit))
}

/// Holds a server's certificate against the one that was accepted, or, when none was, against Windows' list.
#[derive(Debug)]
struct Judge {
    usual: Verifier,
    accepted: Option<String>,
    /// The fingerprint of what each server showed last that wasn't taken.
    refused: Mutex<HashMap<String, String>>,
}

impl ServerCertVerifier for Judge {
    fn verify_server_cert(
        &self,
        certificate: &CertificateDer<'_>,
        between: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let shown = fingerprint(certificate);
        let done = match &self.accepted {
            Some(accepted) if *accepted == shown => Ok(ServerCertVerified::assertion()),
            Some(_) => Err(CertificateError::ApplicationVerificationFailure.into()),
            None => self
                .usual
                .verify_server_cert(certificate, between, name, ocsp, now),
        };
        if done.is_err() {
            let mut refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
            refused.insert(name.to_str().to_ascii_lowercase(), shown);
        }
        done
    }

    // Whoever shows a certificate has to hold its key too, whichever way it was accepted.
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.usual
            .verify_tls12_signature(message, certificate, signed)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.usual
            .verify_tls13_signature(message, certificate, signed)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.usual.supported_verify_schemes()
    }
}

/// The client for one way to a typed address: by http, or by https to one server, as usual or with one certificate. Each knows only
/// the names that were looked up for it, so what one may reach never becomes a way for another.
pub(super) struct Typed {
    pub client: reqwest::Client,
    pub pinned: Arc<Pinned>,
    judge: Arc<Judge>,
}

impl Typed {
    fn new(accepted: Option<&str>) -> Result<Self, String> {
        let not = |_| "the client for the network could not be made".to_string();
        let provider = CryptoProvider::get_default().cloned().ok_or("no crypto")?;
        let judge = Arc::new(Judge {
            usual: Verifier::new(Arc::clone(&provider)).map_err(not)?,
            accepted: accepted.map(str::to_string),
            refused: Mutex::default(),
        });
        let mut tls = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(not)?
            .dangerous()
            .with_custom_certificate_verifier(Arc::clone(&judge) as Arc<dyn ServerCertVerifier>)
            .with_no_client_auth();
        // A server that is let in again without showing its certificate would not be looked at.
        tls.resumption = Resumption::disabled();
        let pinned = Arc::new(Pinned::default());
        let client = builder(&pinned)
            .tls_backend_preconfigured(tls)
            .build()
            .map_err(|_| "the client for the network could not be made".to_string())?;
        Ok(Self {
            client,
            pinned,
            judge,
        })
    }

    /// What the server at this address showed, when that is why it wasn't asked.
    pub fn refused(&self, url: &Url) -> Option<String> {
        let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
        let refused = self.judge.refused.lock();
        let mut refused = refused.unwrap_or_else(PoisonError::into_inner);
        refused.remove(&host.to_ascii_lowercase())
    }
}

impl Net {
    /// The way to an address: a typed one has a client of its own.
    pub(super) fn way(
        &self,
        url: &Url,
        reach: Reach,
        accepted: Option<&str>,
    ) -> Result<Option<Arc<Typed>>, Fail> {
        if reach == Reach::Public {
            return Ok(None);
        }
        let is_secure = url.scheme() == "https";
        let accepted = accepted.filter(|_| is_secure);
        // What a server showed is told by its name alone, so each one is judged apart, also on one PC.
        let key = if is_secure {
            format!("{} {}", url.authority(), accepted.unwrap_or_default())
        } else {
            String::new()
        };
        let mut typed = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(way) = typed.get(&key) {
            return Ok(Some(Arc::clone(way)));
        }
        let way = Arc::new(Typed::new(accepted).map_err(Fail::Error)?);
        typed.insert(key, Arc::clone(&way));
        Ok(Some(way))
    }
}
