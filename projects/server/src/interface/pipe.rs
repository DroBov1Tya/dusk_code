//! The two pipes of an interface program as one stream of frames. Reading and writing are
//! apart: the pump writes frames while the answers to host lines are written by their own
//! tasks, each line whole. A host line is taken out here, so the pump sees only requests.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::Mutex,
};

use super::{PLUGIN_GONE, host::Host};
use crate::{
    local::lines::LineBuffer,
    stream::{Frames, SEND_TIMEOUT, SIGNED_OUT},
};

/// The program's stdin, shared by everything that writes a line to it.
pub(super) struct Writer<W>(Arc<Mutex<Option<W>>>);

impl<W> Clone for Writer<W> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<W: AsyncWrite + Unpin + Send> Writer<W> {
    pub(super) fn new(stream: W) -> Self {
        Self(Arc::new(Mutex::new(Some(stream))))
    }

    /// Writes one whole line; lines of different writers never mix.
    pub(super) async fn line(&self, text: String) -> Result<()> {
        let mut line = text.into_bytes();
        line.push(b'\n');
        let mut stream = self.0.lock().await;
        let stream = stream.as_mut().context("the pipe is closed")?;
        stream.write_all(&line).await?;
        stream.flush().await?;
        Ok(())
    }

    /// Closes the pipe for every writer: the program reads the end of its stdin.
    async fn close(&self) {
        if let Some(mut stream) = self.0.lock().await.take() {
            let _ = stream.shutdown().await;
        }
    }
}

pub(super) struct Pipe<R, W> {
    reader: R,
    buffer: LineBuffer,
    writer: Writer<W>,
    host: Host<W>,
    /// Why this side closed the stream, when it did.
    closed: Option<String>,
    /// Whether the program closed its stdout.
    left: bool,
}

impl<R, W> Pipe<R, W>
where
    R: AsyncRead + Unpin + Send,
    W: AsyncWrite + Unpin + Send + 'static,
{
    pub(super) fn new(reader: R, writer: Writer<W>, max_line: usize, host: Host<W>) -> Self {
        Self {
            reader,
            buffer: LineBuffer::new(max_line),
            writer,
            host,
            closed: None,
            left: false,
        }
    }

    pub(super) fn set_max_line(&mut self, max_line: usize) {
        self.buffer.set_max_line(max_line);
    }

    /// Why this side closed the stream: a line that is not a request, one too long, or the
    /// plugin gone.
    pub(super) fn closed(&self) -> Option<&str> {
        self.closed.as_deref()
    }

    /// Whether the program closed its stdout, as it does when it exits.
    pub(super) fn left(&self) -> bool {
        self.left
    }

    /// The next line that is not empty, host lines included; none when the program left.
    /// Safe to cancel: what was read stays in the buffer.
    pub(super) async fn line(&mut self) -> Result<Option<String>> {
        loop {
            match self.buffer.take_line() {
                Ok(Some(line)) if line.is_empty() => continue,
                Ok(Some(line)) => return Ok(Some(line)),
                Ok(None) => {}
                Err(error) => {
                    self.close(&error.to_string()).await;
                    return Err(error);
                }
            }
            let mut chunk = [0u8; 16 * 1024];
            let read = self.reader.read(&mut chunk).await?;
            if read == 0 {
                self.left = true;
                if !self.buffer.is_empty() {
                    bail!("the program left in the middle of a line");
                }
                return Ok(None);
            }
            self.buffer.extend(&chunk[..read]);
        }
    }
}

impl<R, W> Frames for Pipe<R, W>
where
    R: AsyncRead + Unpin + Send,
    W: AsyncWrite + Unpin + Send + 'static,
{
    async fn next(&mut self) -> Result<Option<String>> {
        loop {
            match self.line().await? {
                // Answered on a task of its own; the pump never sees it.
                Some(line) if self.host.take(&line) => continue,
                line => return Ok(line),
            }
        }
    }

    async fn send(&mut self, text: String) -> Result<()> {
        self.writer.line(text).await
    }

    async fn close(&mut self, reason: &str) {
        // The pump's word for a session that is over; here it is the plugin that is.
        let reason = match reason {
            SIGNED_OUT => PLUGIN_GONE,
            other => other,
        };
        self.closed = Some(reason.to_owned());
        let closed = serde_json::json!({ "Closed": { "reason": reason } });
        let _ = tokio::time::timeout(SEND_TIMEOUT, self.writer.line(closed.to_string())).await;
        self.writer.close().await;
    }
}

impl<R, W> Drop for Pipe<R, W> {
    fn drop(&mut self) {
        // A host answer still being written must not keep the program's stdin open.
        if let Ok(mut stream) = self.writer.0.try_lock() {
            stream.take();
        }
    }
}
