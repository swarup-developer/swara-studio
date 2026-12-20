//! Universal note parser supporting Western notation (C4 D#4 Bb3),
//! Indian Sargam (Sa Re ga Ma ma Pa Dha ni Ni, S R G M), chords [C4 E4 G4],
//! rests (-), durations (:2, :0.5), bar separators (|), and inline comments.

use crate::music::{NoteEvent, ParsedScore};

/// Parse a Western note token like "C4", "F#5", "Bb3", "Bb", or "E" (uses default octave).
fn parse_western(token: &str, default_octave: i32) -> Option<u8> {
    let mut chars = token.chars().peekable();
    let letter = chars.next()?;
    let base: i32 = match letter {
        'C' | 'c' => 0,
        'D' | 'd' => 2,
        'E' | 'e' => 4,
        'F' | 'f' => 5,
        'G' | 'g' => 7,
        'A' | 'a' => 9,
        'B' | 'b' => 11,
        _ => return None,
    };

    let mut accidental = 0;
    while let Some(&c) = chars.peek() {
        match c {
            '#' | '♯' => {
                accidental += 1;
                chars.next();
            }
            'b' | '♭' => {
                accidental -= 1;
                chars.next();
            }
            _ => break,
        }
    }

    let rest: String = chars.collect();
    let octave = if rest.is_empty() {
        default_octave
    } else {
        rest.parse::<i32>().ok()?
    };

    let midi = octave
        .checked_add(1)?
        .checked_mul(12)?
        .checked_add(base)?
        .checked_add(accidental)?;
    if (21..=108).contains(&midi) {
        Some(midi as u8)
    } else {
        None
    }
}

/// Parse an Indian Sargam token relative to a root MIDI note (default 60 = C4).
/// Safe for multi-byte UTF-8 octave markers like `’` (U+2019).
fn parse_sargam(token: &str, root_midi: u8) -> Option<u8> {
    let mut s = token;
    let mut oct_shift: i32 = 0;

    loop {
        if let Some(rest) = s.strip_prefix('.').or_else(|| s.strip_prefix('_')) {
            oct_shift -= 12;
            s = rest;
        } else {
            break;
        }
    }
    loop {
        if let Some(rest) = s
            .strip_suffix('\'')
            .or_else(|| s.strip_suffix('^'))
            .or_else(|| s.strip_suffix('’'))
        {
            oct_shift += 12;
            s = rest;
        } else {
            break;
        }
    }

    let semitone: i32 = match s {
        "सा" => 0,
        "रे" => 2,
        "ग" | "गा" => 4,
        "म" | "मा" => 5,
        "प" | "पा" => 7,
        "ध" | "धा" => 9,
        "नि" | "नी" => 11,
        "Sa" | "SA" | "sa" | "S" | "s" => 0,
        "re" | "r" | "Re-" | "R-" => 1,
        "Re" | "RE" | "R" => 2,
        "ga" | "g" | "Ga-" | "G-" => 3,
        "Ga" | "GA" | "G" => 4,
        "Ma" | "ma" | "m" | "M" => 5,
        "Ma#" | "ma#" | "MA" | "M#" | "m#" => 6,
        "Pa" | "PA" | "pa" | "P" | "p" => 7,
        "dha" | "d" | "Dha-" | "D-" => 8,
        "Dha" | "DHA" | "D" => 9,
        "ni" | "n" | "Ni-" | "N-" => 10,
        "Ni" | "NI" | "N" => 11,
        _ => return None,
    };

    let midi = root_midi as i32 + semitone + oct_shift;
    if (21..=108).contains(&midi) {
        Some(midi as u8)
    } else {
        None
    }
}

/// Strip inline comments (`// ...`) while leaving `C#4` sharp accidentals intact.
fn strip_inline_comment(line: &str) -> &str {
    let trimmed = line.trim();
    if trimmed.starts_with('#') || trimmed.starts_with("//") {
        return "";
    }
    match trimmed.find("//") {
        Some(idx) => trimmed[..idx].trim(),
        None => trimmed,
    }
}

/// Parse a full multi-line score into timed `NoteEvent`s plus `total_beats` and `unknown` tokens.
pub fn parse_score(input: &str, default_octave: i32, sargam_root_midi: u8) -> ParsedScore {
    let mut events = Vec::new();
    let mut unknown = Vec::new();
    let mut beat = 0.0_f64;

    let mut tokens: Vec<String> = Vec::new();
    for line in input.lines() {
        let cleaned = strip_inline_comment(line);
        if cleaned.is_empty() {
            continue;
        }
        let mut chars = cleaned.chars().peekable();
        while let Some(c) = chars.next() {
            if c.is_whitespace() || c == '|' || c == ',' {
                continue;
            }
            if c == '[' {
                let mut chord = String::from("[");
                let mut closed = false;
                for ch in chars.by_ref() {
                    chord.push(ch);
                    if ch == ']' {
                        closed = true;
                        break;
                    }
                }
                if closed && chars.peek() == Some(&':') {
                    while let Some(&ch) = chars.peek() {
                        if ch.is_whitespace() || ch == '|' || ch == ',' {
                            break;
                        }
                        chord.push(chars.next().unwrap());
                    }
                }
                tokens.push(chord);
            } else {
                let mut tok = String::from(c);
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() || ch == '|' || ch == ',' || ch == '[' {
                        break;
                    }
                    tok.push(chars.next().unwrap());
                }
                tokens.push(tok);
            }
        }
    }

    // When the score contains unambiguous Sargam, ambiguous bare G/D use Indian notation.
    let indian = tokens
        .iter()
        .flat_map(|t| t.split(|c: char| c.is_whitespace() || matches!(c, '[' | ']' | ':')))
        .any(|t| {
            !t.is_empty()
                && parse_sargam(t, sargam_root_midi).is_some()
                && parse_western(t, default_octave).is_none()
        });
    let parse_note = |t: &str| {
        if indian {
            parse_sargam(t, sargam_root_midi).or_else(|| parse_western(t, default_octave))
        } else {
            parse_western(t, default_octave).or_else(|| parse_sargam(t, sargam_root_midi))
        }
    };
    for raw in tokens {
        let (body, dur_str) = match raw.rsplit_once(':') {
            Some((b, d)) => (b, Some(d)),
            None => (raw.as_str(), None),
        };
        let duration = match dur_str {
            Some(d) => match d.parse::<f64>() {
                Ok(v) if v > 0.0 && v <= 16.0 => v,
                _ => {
                    unknown.push(format!("{raw} (bad duration)"));
                    1.0
                }
            },
            None => 1.0,
        };

        if body == "-" || body == "_" || body.eq_ignore_ascii_case("rest") || body == "R0" {
            beat += duration;
            continue;
        }

        if body.starts_with('[') && body.ends_with(']') {
            let inner = &body[1..body.len() - 1];
            let mut chord_midi = Vec::new();
            for part in inner.split_whitespace() {
                if let Some(m) = parse_note(part) {
                    chord_midi.push(m);
                } else {
                    unknown.push(part.to_string());
                }
            }
            if !chord_midi.is_empty() {
                events.push(NoteEvent {
                    midi: chord_midi,
                    start_beat: beat,
                    duration_beats: duration,
                    label: body.to_string(),
                    velocity: 0.78,
                });
                beat += duration;
            }
            continue;
        }

        if body.starts_with('[') {
            unknown.push(format!("{raw} (unclosed bracket)"));
            continue;
        }

        if let Some(m) = parse_note(body) {
            events.push(NoteEvent {
                midi: vec![m],
                start_beat: beat,
                duration_beats: duration,
                label: body.to_string(),
                velocity: 0.82,
            });
            beat += duration;
        } else {
            unknown.push(raw);
        }
    }

    ParsedScore {
        events,
        total_beats: beat,
        unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_western_sargam_curly_apostrophe_and_bb() {
        let parsed = parse_score("Bb C4 D4 | Sa Re Sa’ - [C4 E4 G4]:2 // inline", 4, 60);
        assert_eq!(parsed.events.len(), 7);
        assert_eq!(parsed.events[0].midi, vec![70]); // Bb4
        assert_eq!(parsed.events[5].midi, vec![72]); // Sa’ (U+2019) -> C5
        assert_eq!(parsed.events[6].midi, vec![60, 64, 67]);
        assert!(parsed.unknown.is_empty());
    }

    #[test]
    fn sargam_short_forms_devnagari_and_huge_octave() {
        let score = parse_score("S R G M P D N सा रे", 4, 60);
        assert_eq!(
            score.events.iter().map(|e| e.midi[0]).collect::<Vec<_>>(),
            vec![60, 62, 64, 65, 67, 69, 71, 60, 62]
        );
        assert!(parse_score("C2147483647", 4, 60).events.is_empty());
    }

    #[test]
    fn reports_unclosed_bracket_and_bad_duration() {
        let parsed = parse_score("[C4 E4", 4, 60);
        assert!(parsed.events.is_empty());
        assert_eq!(parsed.unknown.len(), 1);

        let parsed2 = parse_score("C4:abc", 4, 60);
        assert_eq!(parsed2.events.len(), 1);
        assert_eq!(parsed2.unknown.len(), 1);
    }
}
