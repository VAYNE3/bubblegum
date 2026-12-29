//! What a note listens to: the microphone, and what the computer plays.

use super::store::Speaker;
use crate::audio_toolkit::audio::Resampled;
use anyhow::{anyhow, Result};
use handy_recorder::{AudioChunk, Channels, ErrorKind, Recorder, RecorderConfig, Sink};
use log::warn;
use rodio::cpal::{
    self,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Instant;

/// A packet of mono audio, and when its last sample was heard.
pub struct Heard {
    pub speaker: Speaker,
    pub samples: Vec<f32>,
    pub at: Instant,
}

/// One open device. Dropping it closes it.
pub struct Source {
    /// Which device this is, to notice when another one takes over.
    device: Option<String>,
    failed: Arc<AtomicBool>,
    /// `None` when the audio already arrives at 16 kHz.
    resampler: Option<Resampled>,
    _stream: Stream,
}

enum Stream {
    Microphone(Recorder<MicrophoneSink>),
    System(#[allow(dead_code)] cpal::Stream),
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Stream::Microphone(recorder) = &self._stream {
            // Fails only when the device already ended the recording.
            let _ = recorder.stop();
        }
    }
}

struct MicrophoneSink(Sender<Heard>);

impl Sink for MicrophoneSink {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        let _ = self.0.send(Heard {
            speaker: Speaker::Me,
            samples: chunk.samples[..chunk.valid_frames].to_vec(),
            at: Instant::now(),
        });
    }
}

impl Source {
    pub fn microphone(
        device: Option<String>,
        channel: Option<u16>,
        to: Sender<Heard>,
    ) -> Result<Self, handy_recorder::Error> {
        let failed = Arc::new(AtomicBool::new(false));
        let open = |channels| {
            let failed = Arc::clone(&failed);
            Recorder::open_with_failure_handler(
                RecorderConfig {
                    device: device.clone(),
                    channels,
                    // 100 ms: nobody waits on these.
                    frames_per_chunk: Some(1_600),
                    ..RecorderConfig::speech()
                },
                move |_| failed.store(true, Ordering::Release),
            )
        };
        let recorder = match open(channel.map_or(Channels::MixToMono, Channels::Only)) {
            Err(e) if e.kind() == ErrorKind::InvalidChannel => open(Channels::MixToMono)?,
            opened => opened?,
        };
        recorder.start(MicrophoneSink(to)).map_err(|e| e.error)?;
        Ok(Self {
            device: device.or_else(default_microphone),
            failed,
            resampler: None,
            _stream: Stream::Microphone(recorder),
        })
    }

    /// Everything playing on the default output, before the volume knob.
    pub fn system(to: Sender<Heard>) -> Result<Self> {
        if !system_audio_supported() {
            return Err(anyhow!("This version of macOS can't share its sound"));
        }
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| anyhow!("There is no output device"))?;
        let config = device.default_output_config()?.config();
        let channels = usize::from(config.channels.max(1));
        let resampler = Resampled::new(config.sample_rate)?;
        let failed = Arc::new(AtomicBool::new(false));
        let on_error = Arc::clone(&failed);
        let stream = device.build_input_stream::<f32, _, _>(
            config,
            move |data, _| {
                let _ = to.send(Heard {
                    speaker: Speaker::Others,
                    samples: data
                        .chunks_exact(channels)
                        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
                        .collect(),
                    at: Instant::now(),
                });
            },
            move |error| {
                // A dropout is not the end of the stream.
                if !matches!(error.kind(), cpal::ErrorKind::Xrun) {
                    warn!("System audio stopped: {error}");
                    on_error.store(true, Ordering::Release);
                }
            },
            None,
        )?;
        stream.play()?;
        Ok(Self {
            device: default_output(),
            failed,
            resampler: Some(resampler),
            _stream: Stream::System(stream),
        })
    }

    /// `samples` at 16 kHz.
    pub fn resample(&mut self, samples: Vec<f32>) -> Result<Vec<f32>> {
        match &mut self.resampler {
            None => Ok(samples),
            Some(resampler) => {
                resampler.push(samples.into_iter())?;
                Ok(resampler.take())
            }
        }
    }

    /// Whether the device is gone, or is no longer the one to listen to.
    pub fn is_stale(&self, wanted: Option<String>) -> bool {
        self.failed.load(Ordering::Acquire) || (wanted.is_some() && wanted != self.device)
    }
}

fn id_of(device: Option<cpal::Device>) -> Option<String> {
    device.and_then(|d| d.id().ok()).map(|id| id.to_string())
}

pub fn default_microphone() -> Option<String> {
    id_of(cpal::default_host().default_input_device())
}

pub fn default_output() -> Option<String> {
    id_of(cpal::default_host().default_output_device())
}

/// macOS shares what it plays from 14.6 on.
pub fn system_audio_supported() -> bool {
    if cfg!(target_os = "macos") {
        shares_sound(&tauri_plugin_os::version().to_string())
    } else {
        cfg!(target_os = "windows")
    }
}

fn shares_sound(macos: &str) -> bool {
    let mut parts = macos.split('.').map(|part| part.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= (14, 6)
}

#[cfg(test)]
mod tests {
    use super::shares_sound;

    #[test]
    fn sound_is_shared_from_macos_14_6() {
        assert!(!shares_sound("11.7.10"));
        assert!(!shares_sound("14.5"));
        assert!(shares_sound("14.6.1"));
        assert!(shares_sound("27.3.0"));
    }
}
