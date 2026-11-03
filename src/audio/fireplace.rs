use std::io::Cursor;

use rodio::{Decoder, Source};

const RECORDING: &[u8] = include_bytes!("../../assets/audio/fireplace.flac");

fn recording() -> Decoder<Cursor<&'static [u8]>> {
    Decoder::new(Cursor::new(RECORDING)).expect("bundled fireplace recording must decode")
}

/// A real wood fire, embedded for offline playback. The recording already has
/// a circular crossfade, so repeating it preserves the natural crackle tails.
pub fn fireplace_source() -> impl Source<Item = f32> + Send {
    recording().repeat_infinite()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_has_headroom_and_a_smooth_loop_boundary() {
        let source = recording();
        assert_eq!(source.channels().get(), 2);
        assert_eq!(source.sample_rate().get(), 44100);
        let samples: Vec<_> = source.collect();
        assert_eq!(samples.len(), 59 * 44100 * 2);
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() < 0.5));
        let rms = (samples.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>()
            / samples.len() as f64)
            .sqrt();
        assert!((0.015..0.1).contains(&rms), "RMS: {rms}");
        for channel in 0..2 {
            let first = samples[channel];
            let last = samples[samples.len() - 2 + channel];
            assert!((first - last).abs() < 0.01, "loop boundary clicks");
        }

        // Exercise the same infinite source the player uses, across a full loop.
        let mut looping = fireplace_source();
        for expected in &samples {
            assert_eq!(looping.next(), Some(*expected));
        }
        for expected in samples.iter().take(4096) {
            assert_eq!(looping.next(), Some(*expected));
        }
    }
}
