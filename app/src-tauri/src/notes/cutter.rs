//! Cuts a long recording into utterances as it arrives, so each is decoded
//! once, right after it was said, and silence is never decoded at all.

use crate::audio_toolkit::SpeechScorer;
use anyhow::Result;
use std::collections::VecDeque;

const SAMPLES_PER_MS: i64 = 16;
/// Kept from before the first voiced frame, so a soft first sound survives.
const LEAD_MS: i64 = 320;
/// Kept after the last voiced frame.
const TRAIL_MS: i64 = 240;
/// A pause this long ends an utterance.
const PAUSE_MS: i64 = 800;
/// Less speech than this is a click or a cough.
const MIN_SPEECH_MS: i64 = 200;
/// From here on, any unvoiced frame will do as a place to cut.
const LONG_MS: i64 = 18_000;
/// And here it is cut wherever it is.
const MAX_MS: i64 = 28_000;
/// Audio arriving later than this after the last came from beyond a gap:
/// Windows sends nothing while nothing plays.
const GAP_MS: i64 = 400;

pub struct Utterance {
    pub start_ms: i64,
    pub end_ms: i64,
    pub samples: Vec<f32>,
}

pub struct Cutter {
    scorer: Box<dyn SpeechScorer>,
    threshold: f32,
    frame: usize,
    /// Less than one frame, waiting for the rest.
    partial: Vec<f32>,
    /// Quiet frames before the next utterance.
    lead: VecDeque<Vec<f32>>,
    /// The utterance under way; empty between utterances.
    current: Vec<f32>,
    start_ms: i64,
    voiced_ms: i64,
    quiet_ms: i64,
    /// The recording's clock at the end of the audio seen so far.
    at_ms: i64,
}

impl Cutter {
    pub fn new(scorer: Box<dyn SpeechScorer>, threshold: f32) -> Self {
        let frame = scorer.frame_samples();
        Self {
            scorer,
            threshold,
            frame,
            partial: Vec::new(),
            lead: VecDeque::new(),
            current: Vec::new(),
            start_ms: 0,
            voiced_ms: 0,
            quiet_ms: 0,
            at_ms: 0,
        }
    }

    /// Adds audio whose last sample was heard at `at_ms`. Returns the
    /// utterances that ended in it.
    pub fn push(&mut self, pcm: &[f32], at_ms: i64) -> Result<Vec<Utterance>> {
        let mut done = Vec::new();
        let from_ms = at_ms - pcm.len() as i64 / SAMPLES_PER_MS;
        if from_ms - self.at_ms > GAP_MS {
            done.extend(self.flush());
        }
        self.at_ms = at_ms;
        self.partial.extend_from_slice(pcm);
        let whole = self.partial.len() / self.frame * self.frame;
        if whole == 0 {
            return Ok(done);
        }
        let frames: Vec<f32> = self.partial.drain(..whole).collect();
        let probs = self.scorer.score(&frames)?;
        // Every frame's end, counted back from the end of what just came.
        let mut left = (whole + self.partial.len()) as i64;
        for (frame, prob) in frames.chunks_exact(self.frame).zip(probs) {
            left -= self.frame as i64;
            let end_ms = at_ms - left / SAMPLES_PER_MS;
            done.extend(self.frame(frame, prob >= self.threshold, end_ms));
        }
        Ok(done)
    }

    /// Ends the utterance under way, if there is one.
    pub fn flush(&mut self) -> Option<Utterance> {
        self.partial.clear();
        self.lead.clear();
        self.end()
    }

    fn frame(&mut self, frame: &[f32], voiced: bool, end_ms: i64) -> Option<Utterance> {
        let frame_ms = self.frame as i64 / SAMPLES_PER_MS;
        if self.current.is_empty() {
            self.lead.push_back(frame.to_vec());
            if !voiced {
                while self.lead.len() as i64 * frame_ms > LEAD_MS {
                    self.lead.pop_front();
                }
                return None;
            }
            self.start_ms = (end_ms - self.lead.len() as i64 * frame_ms).max(0);
            self.current = self.lead.drain(..).flatten().collect();
            self.voiced_ms = frame_ms;
            self.quiet_ms = 0;
            return None;
        }
        self.current.extend_from_slice(frame);
        if voiced {
            self.voiced_ms += frame_ms;
            self.quiet_ms = 0;
        } else {
            self.quiet_ms += frame_ms;
        }
        let length = self.current.len() as i64 / SAMPLES_PER_MS;
        let ended = self.quiet_ms >= PAUSE_MS || (length >= LONG_MS && !voiced) || length >= MAX_MS;
        if ended {
            self.end()
        } else {
            None
        }
    }

    fn end(&mut self) -> Option<Utterance> {
        let mut samples = std::mem::take(&mut self.current);
        if samples.is_empty() || self.voiced_ms < MIN_SPEECH_MS {
            return None;
        }
        let extra = (self.quiet_ms - TRAIL_MS).max(0) * SAMPLES_PER_MS;
        samples.truncate(samples.len().saturating_sub(extra as usize));
        Some(Utterance {
            start_ms: self.start_ms,
            end_ms: self.start_ms + samples.len() as i64 / SAMPLES_PER_MS,
            samples,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_toolkit::vad::VadFrame;
    use crate::audio_toolkit::VoiceActivityDetector;

    /// A frame is speech when its first sample is above zero.
    struct Loud;
    impl VoiceActivityDetector for Loud {
        fn push_frame<'a>(&'a mut self, _: &'a [f32]) -> Result<VadFrame<'a>> {
            Ok(VadFrame::Noise)
        }
        fn frame_samples(&self) -> usize {
            512
        }
    }
    impl SpeechScorer for Loud {
        fn score(&mut self, frames: &[f32]) -> Result<Vec<f32>> {
            Ok(frames.chunks(512).map(|f| f[0]).collect())
        }
    }

    /// Plays `(level, ms)` stretches in 100 ms packets, then stops.
    fn play(script: &[(f32, usize)]) -> Vec<Utterance> {
        let audio: Vec<f32> = script
            .iter()
            .flat_map(|&(level, ms)| std::iter::repeat_n(level, ms * 16))
            .collect();
        let mut cutter = Cutter::new(Box::new(Loud), 0.5);
        let mut out = Vec::new();
        let mut at = 0;
        for packet in audio.chunks(1_600) {
            at += packet.len() as i64 / 16;
            out.extend(cutter.push(packet, at).unwrap());
        }
        out.extend(cutter.flush());
        out
    }

    #[test]
    fn a_pause_ends_an_utterance_and_silence_is_dropped() {
        let out = play(&[(0.0, 5_000), (1.0, 2_000), (0.0, 4_000), (1.0, 1_000)]);
        assert_eq!(out.len(), 2);
        assert!((4_600..=5_000).contains(&out[0].start_ms), "{}", out[0].start_ms);
        assert!((7_000..=7_400).contains(&out[0].end_ms), "{}", out[0].end_ms);
        assert!((10_600..=11_000).contains(&out[1].start_ms));
    }

    #[test]
    fn short_pauses_stay_inside_and_clicks_are_ignored() {
        assert_eq!(play(&[(1.0, 900), (0.0, 500), (1.0, 900)]).len(), 1);
        assert!(play(&[(0.0, 1_000), (1.0, 60), (0.0, 3_000)]).is_empty());
        assert!(play(&[(0.0, 60_000)]).is_empty());
    }

    #[test]
    fn a_monologue_is_cut_at_a_breath_and_loses_nothing() {
        let out = play(&[(1.0, 20_000), (0.0, 100), (1.0, 40_000)]);
        assert!(out.iter().all(|u| u.samples.len() <= 28_100 * 16));
        assert!((19_900..=20_200).contains(&out[0].end_ms), "{}", out[0].end_ms);
        let total: usize = out.iter().map(|u| u.samples.len()).sum();
        assert!(total >= 59_900 * 16, "{total}");
    }

    #[test]
    fn a_gap_in_the_audio_keeps_the_time() {
        let mut cutter = Cutter::new(Box::new(Loud), 0.5);
        let speech = vec![1.0; 16_000];
        assert!(cutter.push(&speech, 1_000).unwrap().is_empty());
        let first = cutter.push(&speech, 60_000).unwrap();
        assert_eq!(first.len(), 1);
        assert!(first[0].end_ms <= 1_000);
        let second = cutter.flush().unwrap();
        assert!((58_900..=59_100).contains(&second.start_ms), "{}", second.start_ms);
    }
}
