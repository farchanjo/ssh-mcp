//! Line-buffered NDJSON writer. Flushes after every event so consumers see updates immediately.
use tokio::io::AsyncWriteExt;

use crate::embed::format_error::FormatError;
use crate::embed::formatter::Event;
use crate::embed::formatter::encode_line;
use tokio::io::AsyncWrite;
/// Line-buffered NDJSON writer. Flushes after every event so consumers
/// see updates with sub-millisecond latency.
#[derive(Debug)]
pub struct NdjsonWriter<W> {
    inner: W,
}

impl<W> NdjsonWriter<W>
where
    W: AsyncWrite + Unpin,
{
    /// Wrap an async writer (typically `tokio::io::stdout()`).
    #[must_use]
    pub const fn new(inner: W) -> Self {
        Self { inner }
    }

    /// Encode and write one event followed by `\n`. Flushes the
    /// underlying writer so the line is immediately visible.
    ///
    /// # Errors
    /// Surfaces [`FormatError::Encode`] when `serde_json` rejects the
    /// event and [`FormatError::Io`] on broken stdout.
    pub async fn write(&mut self, event: &Event) -> Result<(), FormatError> {
        let line = encode_line(event)?;
        self.inner
            .write_all(line.as_bytes())
            .await
            .map_err(|err| FormatError::Io(err.to_string()))?;
        self.inner
            .write_all(b"\n")
            .await
            .map_err(|err| FormatError::Io(err.to_string()))?;
        self.inner
            .flush()
            .await
            .map_err(|err| FormatError::Io(err.to_string()))?;
        Ok(())
    }

    /// Drain any buffered bytes (useful before shutdown).
    ///
    /// # Errors
    /// Surfaces [`FormatError::Io`] on broken stdout.
    pub async fn shutdown(&mut self) -> Result<(), FormatError> {
        self.inner
            .flush()
            .await
            .map_err(|err| FormatError::Io(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::ids::SessionId;
    use crate::embed::formatter::Event;
    use crate::embed::ndjson_writer::NdjsonWriter;

    fn ack_session(sid: &str, id: &str) -> Event {
        Event::Ack {
            id: Some(id.to_string()),
            sid: Some(SessionId::new(sid.to_string())),
            cid: None,
            shid: None,
            sub_id: None,
            tid: None,
            uri: None,
        }
    }

    #[tokio::test]
    async fn writer_appends_newline_and_flushes() -> Result<(), Box<dyn std::error::Error>> {
        let buf: Vec<u8> = Vec::new();
        let mut w = NdjsonWriter::new(buf);
        w.write(&ack_session("s1", "c1")).await?;
        let bytes = w.inner;
        let s = std::str::from_utf8(&bytes)?;
        assert!(s.ends_with('\n'));
        assert!(s.contains("\"sid\":\"s1\""));
        Ok(())
    }

    #[tokio::test]
    async fn writer_concatenates_multiple_events() -> Result<(), Box<dyn std::error::Error>> {
        let buf: Vec<u8> = Vec::new();
        let mut w = NdjsonWriter::new(buf);
        w.write(&ack_session("s1", "c1")).await?;
        w.write(&ack_session("s2", "c2")).await?;
        let s = std::str::from_utf8(&w.inner)?;
        let lines: Vec<&str> = s.trim_end_matches('\n').split('\n').collect();
        assert_eq!(lines.len(), 2);
        Ok(())
    }

    #[tokio::test]
    async fn writer_shutdown_is_idempotent() -> Result<(), Box<dyn std::error::Error>> {
        let buf: Vec<u8> = Vec::new();
        let mut w = NdjsonWriter::new(buf);
        w.write(&ack_session("s1", "c1")).await?;
        w.shutdown().await?;
        // No second write needed; just confirm the call returns.
        w.shutdown().await?;
        Ok(())
    }
}
