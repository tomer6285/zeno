use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

use rodio::Decoder;

use crate::audio::track::{TrackCategory, TrackId, TrackInfo};
use crate::config::AppConfig;

pub fn sounds_dir() -> PathBuf {
    AppConfig::config_path().with_file_name("sounds")
}

pub fn discover_user_sounds() -> Vec<TrackInfo> {
    let Ok(entries) = fs::read_dir(sounds_dir()) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let legacy = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("aac") || ext.eq_ignore_ascii_case("m4a")
                });
            (is_audio_file(path) || legacy) && path.is_file()
        })
        .collect();
    paths.sort();
    paths.into_iter().map(custom_track).collect()
}

pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["mp3", "wav", "ogg", "flac"]
                .iter()
                .any(|format| ext.eq_ignore_ascii_case(format))
        })
}

fn custom_track(path: PathBuf) -> TrackInfo {
    let filename = path.file_name().expect("sound path has a filename");
    let id = match filename.to_str() {
        Some(name) => name.replace('%', "%25"),
        None => filename
            .as_encoded_bytes()
            .iter()
            .map(|byte| format!("%{byte:02X}"))
            .collect(),
    };
    let stem = path.file_stem().unwrap_or(filename).to_string_lossy();
    let title = stem
        .split(['-', '_'])
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut track = TrackInfo::new(
        TrackId::Custom(format!("custom:{id}")),
        title,
        format!("User file: {}", filename.to_string_lossy()),
        TrackCategory::Custom,
    );
    track.custom_path = Some(path);
    track
}

pub fn import_user_sound(source: &Path) -> io::Result<TrackInfo> {
    if !is_audio_file(source) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose an MP3, WAV, Ogg Vorbis, or FLAC file.",
        ));
    }
    if !source.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose a regular audio file.",
        ));
    }

    let mut input = File::open(source)?;
    let dir = sounds_dir();
    fs::create_dir_all(&dir)?;
    let mut staged = tempfile::NamedTempFile::new_in(&dir)?;
    io::copy(&mut input, &mut staged)?;
    let mut decoder = Decoder::new(BufReader::new(staged.reopen()?)).map_err(|err| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Cannot decode audio: {err}"),
        )
    })?;
    if decoder.next().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Audio file has no samples.",
        ));
    }
    drop(decoder);

    let filename = source.file_name().expect("regular file has a filename");
    let stem = source.file_stem().expect("supported filename has a stem");
    let extension = source.extension().expect("extension was checked");
    let config = AppConfig::load();
    for suffix in 1.. {
        let destination = if suffix == 1 {
            dir.join(filename)
        } else {
            let mut name = stem.to_os_string();
            name.push(format!(" ({suffix})."));
            name.push(extension);
            dir.join(name)
        };

        let track = custom_track(destination.clone());
        if config.removed_sounds.contains(track.id.as_str()) {
            continue;
        }
        match staged.persist_noclobber(&destination) {
            Ok(_) => return Ok(track),
            Err(err) if err.error.kind() == io::ErrorKind::AlreadyExists => staged = err.file,
            Err(err) => return Err(err.error),
        }
    }
    unreachable!()
}
