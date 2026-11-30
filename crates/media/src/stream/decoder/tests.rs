//! The decoder creek's reader thread runs, driven the way that thread drives it but on the test's
//! own thread, so no timing picks the path a seek takes.

use std::path::{Path, PathBuf};

use creek::{DataBlock, Decoder};

use super::FrameDecoder;

const BLOCK: usize = 8192;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

/// Decodes blocks until the playhead reaches the end, as a cache filled past it does.
fn read_to_end(decoder: &mut FrameDecoder, channels: usize) {
    let mut block = DataBlock::new(channels, BLOCK);
    while (decoder.current_frame() as u64) < decoder.frames {
        block.clear();
        decoder.decode(&mut block).expect("decodes");
    }
}

// A seek gives the frames the file decodes to whatever the decoder did before it: just opened,
// read to the end (where a cache filled to the end leaves it before creek asks for a temporary
// seek cache), or seeked to the end (creek's look-ahead seek past a short file). Why: which of
// these comes before a seek depends on when creek's reader thread takes its messages, and
// cut.ogg seeked at 1 after a read to the end gave silence (see `PREROLL_FRAMES`).
#[test]
fn a_seek_gives_the_same_frames_from_every_state() {
    let text = std::fs::read_to_string(fixture("p45_expected.json")).expect("p45_expected");
    let answers: serde_json::Value = serde_json::from_str(&text).expect("parses");
    let dir = fixture(answers["dir"].as_str().expect("dir"));
    let cases = ["flac", "lossy"]
        .iter()
        .flat_map(|group| answers[group].as_object().expect("a group").values());
    for case in cases {
        let path = dir.join(case["file"].as_str().expect("file"));
        let decoded = crate::decode::decode(&path).expect("decodes");
        let (channels, frames) = (decoded.channels, decoded.frames());
        let tolerance = case["tolerance"].as_f64().unwrap_or(0.0) as f32;
        let starts = [
            0,
            1,
            2,
            63,
            64,
            1151,
            1152,
            4000,
            4095,
            4096,
            4097,
            frames - 300,
            frames - 1,
        ];
        for state in ["opened", "read to the end", "seeked to the end"] {
            for start in starts {
                let (mut decoder, _) =
                    FrameDecoder::new(path.clone(), 0, BLOCK, ()).expect("opens");
                match state {
                    "read to the end" => read_to_end(&mut decoder, channels),
                    "seeked to the end" => decoder.seek(frames).expect("seeks"),
                    _ => {}
                }
                decoder.seek(start).expect("seeks");
                let mut block = DataBlock::new(channels, BLOCK);
                decoder.decode(&mut block).expect("decodes");
                let read = block.block[0].len();
                assert_eq!(
                    read,
                    BLOCK.min(frames - start),
                    "{path:?} {state} at {start}"
                );
                for k in 0..read {
                    let at = start + k;
                    for (c, plane) in block.block.iter().enumerate() {
                        let off = (plane[k] - decoded.samples[at * channels + c]).abs();
                        assert!(
                            off <= tolerance,
                            "{path:?} {state}, seeked at {start}: frame {at} channel {c} {}, \
                             off by {off}",
                            plane[k]
                        );
                    }
                }
            }
        }
    }
}
