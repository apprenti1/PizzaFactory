//! Framing TCP : longueur 4 octets big-endian + payload CBOR.

use anyhow::{bail, Context, Result};
use ciborium::value::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Envoie un message CBOR avec un préfixe de longueur 4 octets BE.
pub async fn send_frame<W: AsyncWriteExt + Unpin>(w: &mut W, v: &Value) -> Result<()> {
    let mut buf = Vec::new();
    ciborium::ser::into_writer(v, &mut buf)
        .map_err(|e| anyhow::anyhow!("CBOR encode: {e}"))?;
    w.write_all(&(buf.len() as u32).to_be_bytes()).await?;
    w.write_all(&buf).await?;
    Ok(())
}

/// Reçoit un message CBOR précédé d'un préfixe de longueur 4 octets BE.
pub async fn recv_frame<R: AsyncReadExt + Unpin>(r: &mut R) -> Result<Value> {
    let mut hdr = [0u8; 4];
    r.read_exact(&mut hdr).await.context("read frame header")?;
    let len = u32::from_be_bytes(hdr) as usize;
    if len > 16 * 1024 * 1024 {
        bail!("frame trop grand : {len} octets");
    }
    let mut data = vec![0u8; len];
    r.read_exact(&mut data).await.context("read frame body")?;
    ciborium::de::from_reader(data.as_slice())
        .map_err(|e| anyhow::anyhow!("CBOR decode: {e}"))
}
