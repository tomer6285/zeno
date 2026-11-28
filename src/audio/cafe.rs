use std::io::Cursor;

use rodio::{Decoder, Source};

const RECORDING: &[u8] = include_bytes!("../../assets/audio/cafe.flac");

fn recording() -> Decoder<Cursor<&'static [u8]>> {
    Decoder::new(Cursor::new(RECORDING)).expect("bundled café recording must decode")
}

pub fn cafe_source() -> impl Source<Item = f32> + Send {
    recording().repeat_infinite()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_loops_with_headroom() {
        let recording = recording();
        assert_eq!(recording.channels().get(), 2);
        assert_eq!(recording.sample_rate().get(), 24_000);
        let samples: Vec<_> = recording.collect();
        assert_eq!(samples.len(), 108 * 24_000 * 2);
        assert!(
            samples
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() < 0.5)
        );

        let mut looping = cafe_source();
        let last_frame: Vec<_> = looping.by_ref().skip(samples.len() - 2).take(2).collect();
        assert_eq!(last_frame, samples[samples.len() - 2..]);
        let first_frame: Vec<_> = looping.take(2).collect();
        assert_eq!(first_frame, samples[..2]);
        for (last, first) in last_frame.iter().zip(first_frame) {
            assert!((last - first).abs() < 0.01, "loop boundary clicks");
        }
    }
}
