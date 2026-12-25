use tauri::async_runtime::JoinHandle;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioSource {
    Pipe {
        path: String,
        rate: u32,
        channels: u16,
    },
    Silent,
}

pub struct Audio {
    pub source: AudioSource,
    writer: Option<JoinHandle<()>>,
}

pub async fn start() -> Audio {
    #[cfg(windows)]
    match windows_only::start().await {
        Ok((source, writer)) => {
            crate::logging::info!("[audio] loopback up: {source:?}");
            return Audio {
                source,
                writer: Some(writer),
            };
        }
        Err(e) => crate::logging::warn!("[audio] silence: {e}"),
    }
    Audio {
        source: AudioSource::Silent,
        writer: None,
    }
}

impl Audio {
    pub async fn stop(mut self) {
        if let Some(writer) = self.writer.take() {
            writer.abort();
            let _ = writer.await;
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if let Some(writer) = &self.writer {
            writer.abort();
        }
    }
}

#[cfg(windows)]
mod windows_only;
