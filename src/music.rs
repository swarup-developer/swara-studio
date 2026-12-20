//! Music theory helpers: MIDI conversion, transposition, instrument catalog.

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NoteEvent {
    /// MIDI note numbers (e.g. 60 = C4). Multiple entries = chord.
    pub midi: Vec<u8>,
    /// Start beat from beginning of piece.
    pub start_beat: f64,
    /// Duration in beats.
    pub duration_beats: f64,
    /// Original human-readable token (for screen readers & timeline).
    pub label: String,
    /// Velocity (0.0 - 1.0).
    pub velocity: f32,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ParsedScore {
    pub events: Vec<NoteEvent>,
    pub total_beats: f64,
    pub unknown: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct InstrumentInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub source: &'static str,
    pub license: &'static str,
}

/// Curated open-source, real-sampled instruments (aligned 1:1 with frontend/src/lib/audio.ts).
pub fn instruments() -> Vec<InstrumentInfo> {
    vec![
        InstrumentInfo {
            id: "splendid-grand",
            name: "Concert Grand Piano",
            category: "Piano",
            source: "smplr / SplendidGrandPiano",
            license: "Open / Free samples",
        },
        InstrumentInfo {
            id: "electric-piano",
            name: "Electric Piano (CP80)",
            category: "Piano",
            source: "smplr / ElectricPiano",
            license: "Open / Free samples",
        },
        InstrumentInfo {
            id: "acoustic-grand",
            name: "Bright Acoustic Piano",
            category: "Piano",
            source: "MusyngKite SoundFont",
            license: "CC BY-SA 3.0",
        },
        InstrumentInfo {
            id: "guitar-nylon",
            name: "Acoustic Guitar (Nylon)",
            category: "Guitar",
            source: "MusyngKite SoundFont",
            license: "CC BY-SA 3.0",
        },
        InstrumentInfo {
            id: "guitar-steel",
            name: "Acoustic Guitar (Steel)",
            category: "Guitar",
            source: "MusyngKite SoundFont",
            license: "CC BY-SA 3.0",
        },
        InstrumentInfo {
            id: "concert-flute",
            name: "Concert Flute",
            category: "Flute",
            source: "MusyngKite SoundFont",
            license: "CC BY-SA 3.0",
        },
        InstrumentInfo {
            id: "pan-flute",
            name: "Pan Flute (Bansuri Vibe)",
            category: "Flute",
            source: "MusyngKite SoundFont",
            license: "CC BY-SA 3.0",
        },
        InstrumentInfo {
            id: "strings",
            name: "Orchestral Strings",
            category: "Ensemble",
            source: "MusyngKite SoundFont",
            license: "CC BY-SA 3.0",
        },
        InstrumentInfo {
            id: "sitar",
            name: "Indian Sitar (Raikar recordings)",
            category: "Indian",
            source: "Discord SFZ GM Bank / Dr. Narayan Bhagawan Raikar",
            license: "CC0 1.0",
        },
    ]
}

/// Convert a MIDI note number to Western scientific pitch notation (e.g. 60 -> "C4").
pub fn midi_to_name(midi: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = (midi as i32 / 12) - 1;
    let pitch = NAMES[(midi % 12) as usize];
    format!("{pitch}{octave}")
}

/// Transpose a MIDI note safely within playable piano range (21..=108).
pub fn transpose_midi(midi: u8, semitones: i8) -> u8 {
    let val = midi as i16 + semitones as i16;
    val.clamp(21, 108) as u8
}
