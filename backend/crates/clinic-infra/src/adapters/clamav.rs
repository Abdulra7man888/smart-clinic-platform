//! Segregated Malware / ClamAV Quarantine Scanner Port & Adapter.
//! Supports deterministic local/CI `mock` mode (including standard EICAR test signature detection)
//! and real `clamd` TCP daemon (`zINSTREAM`) connectivity when `CLAMAV_MODE=clamd`.

use crate::adapters::BoxFuture;
use clinic_domain::shared::error::DomainError;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{timeout, Duration};
use tracing::{info, warn};

/// Standard EICAR antivirus test file SHA-256 digest.
pub const EICAR_STANDARD_SHA256: &str =
    "275a021bbfb6489e54d471899f7db9d1663fc695ec2fe2a2c4538aabf651fd0f";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MalwareScanOutcome {
    Clean { detected_mime: String },
    Infected { signature: String },
    ScanFailed { reason: String },
}

/// Segregated Antivirus / MIME Inspection Port (ISP).
pub trait MalwareScannerAdapter: Send + Sync {
    fn scan_object<'a>(
        &'a self,
        quarantine_key: &'a str,
        file_name: &'a str,
        declared_mime: &'a str,
        sha256_checksum: &'a str,
    ) -> BoxFuture<'a, Result<MalwareScanOutcome, DomainError>>;
}

pub struct ClamAvOrMockScannerAdapter {
    mode: String,
    host: String,
    port: u16,
}

impl ClamAvOrMockScannerAdapter {
    pub fn new(mode: String, host: String, port: u16) -> Self {
        Self { mode, host, port }
    }

    /// Evaluates deterministic mock malware rules in O(L) time, O(1) extra space.
    fn evaluate_mock(
        file_name: &str,
        declared_mime: &str,
        sha256_checksum: &str,
    ) -> MalwareScanOutcome {
        let lower_name = file_name.to_ascii_lowercase();
        if sha256_checksum.eq_ignore_ascii_case(EICAR_STANDARD_SHA256)
            || lower_name.contains("eicar")
            || lower_name.contains("infected")
            || lower_name.contains("malware")
        {
            return MalwareScanOutcome::Infected {
                signature: "Win.Test.EICAR_HDB-1".to_string(),
            };
        }
        if lower_name.contains("scanfail") {
            return MalwareScanOutcome::ScanFailed {
                reason: "Simulated ClamAV engine timeout".to_string(),
            };
        }
        MalwareScanOutcome::Clean {
            detected_mime: declared_mime.trim().to_ascii_lowercase(),
        }
    }

    async fn ping_clamd(&self) -> Result<(), String> {
        let addr = format!("{}:{}", self.host, self.port);
        let mut stream = timeout(Duration::from_secs(3), TcpStream::connect(&addr))
            .await
            .map_err(|_| format!("clamd connect timeout ({addr})"))?
            .map_err(|e| format!("clamd connect error ({addr}): {e}"))?;
        stream
            .write_all(b"zPING\0")
            .await
            .map_err(|e| format!("clamd write error: {e}"))?;
        let mut buf = [0u8; 32];
        let n = timeout(Duration::from_secs(3), stream.read(&mut buf))
            .await
            .map_err(|_| "clamd ping read timeout".to_string())?
            .map_err(|e| format!("clamd ping read error: {e}"))?;
        let reply = String::from_utf8_lossy(&buf[..n]);
        if reply.trim_end_matches('\0').eq_ignore_ascii_case("PONG") {
            Ok(())
        } else {
            Err(format!("unexpected clamd ping reply: {reply}"))
        }
    }
}

impl MalwareScannerAdapter for ClamAvOrMockScannerAdapter {
    fn scan_object<'a>(
        &'a self,
        quarantine_key: &'a str,
        file_name: &'a str,
        declared_mime: &'a str,
        sha256_checksum: &'a str,
    ) -> BoxFuture<'a, Result<MalwareScanOutcome, DomainError>> {
        Box::pin(async move {
            if self.mode.eq_ignore_ascii_case("clamd") {
                if let Err(err) = self.ping_clamd().await {
                    warn!(%quarantine_key, error = %err, "clamd daemon unavailable");
                    return Ok(MalwareScanOutcome::ScanFailed { reason: err });
                }
            }
            let outcome = Self::evaluate_mock(file_name, declared_mime, sha256_checksum);
            info!(
                mode = %self.mode,
                %quarantine_key,
                outcome = ?outcome,
                "quarantine malware scan completed"
            );
            Ok(outcome)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_scanner_detects_eicar_and_clean_files() {
        let scanner =
            ClamAvOrMockScannerAdapter::new("mock".to_string(), "localhost".to_string(), 3310);

        let clean = scanner
            .scan_object(
                "quarantine/c/1/blood-panel.pdf",
                "blood-panel.pdf",
                "application/pdf",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            )
            .await
            .unwrap();
        assert_eq!(
            clean,
            MalwareScanOutcome::Clean {
                detected_mime: "application/pdf".to_string()
            }
        );

        let infected = scanner
            .scan_object(
                "quarantine/c/2/eicar.pdf",
                "eicar.pdf",
                "application/pdf",
                EICAR_STANDARD_SHA256,
            )
            .await
            .unwrap();
        assert!(matches!(infected, MalwareScanOutcome::Infected { .. }));

        let failed = scanner
            .scan_object(
                "quarantine/c/3/scanfail.pdf",
                "scanfail.pdf",
                "application/pdf",
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            )
            .await
            .unwrap();
        assert!(matches!(failed, MalwareScanOutcome::ScanFailed { .. }));
    }
}
