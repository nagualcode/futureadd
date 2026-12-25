//! The second voice of Harmony: from the length of a period to an interval.
//!
//! In the original this is not done by the signal processor but by the box's
//! control processor, which asks for the period whenever it comes round, looks
//! up which note it is, and sends back how far to shift. It has a table
//! of twelve intervals for every scale and every choice of interval, and turns
//! it to the key. Between two notes it draws a straight line, so a bent string
//! bends the second voice too, only not always by the same amount.

/// Lengths of the twelve notes from E down to F, and the next E, in 1/7.818 of
/// a sample, in the octave where the table is. `[DUMP]` They are 12 cents flat
/// of a tuning fork: a note that is in tune gets seven eighths of its own
/// interval and one eighth of its neighbour's.
const NOTES: [i32; 13] = [269_700, 254_600, 240_300, 226_800, 214_100, 202_000, 190_700, 180_000, 169_900, 160_400, 151_400, 142_900, 134_900];
/// Those units in a sample, 28 bits behind the point. `[DUMP]`
const UNITS: i64 = 0x7d17_45d1;

pub const INTERVALS: [&str; 14] = ["Octave down", "7th down", "6th down", "5th down", "4th down", "3rd down", "2nd down", "2nd up", "3rd up", "4th up", "5th up", "6th up", "7th up", "Octave up"];
pub const KEYS: [&str; 12] = ["E", "F", "Gb", "G", "Ab", "A", "Bb", "B", "C", "Db", "D", "Eb"];
pub const SCALES: [&str; 6] = ["Major", "Minor", "Dorian", "Mixolydian", "Lydian", "Harmonic minor"];

/// Semitones over the twelve notes from the key note up: sevenths, sixths,
/// thirds and seconds down, then seconds, thirds, sixths and sevenths up.
/// Notes outside the scale get what the original gives them. `[DUMP]`
const STEPS: [[[i8; 12]; 8]; 6] = [
    // Major
    [
        [-10, -11, -10, -10, -11, -10, -11, -10, -11, -10, -10, -11],
        [-8, -9, -9, -9, -9, -8, -9, -8, -9, -9, -9, -9],
        [-3, -4, -3, -3, -4, -3, -4, -3, -4, -4, -4, -4],
        [-1, -2, -2, -2, -2, -1, -2, -2, -3, -2, -2, -2],
        [2, 1, 2, 2, 1, 2, 1, 2, 1, 2, 2, 1],
        [4, 3, 3, 3, 3, 4, 3, 4, 3, 3, 3, 3],
        [9, 8, 9, 9, 8, 9, 8, 9, 8, 8, 8, 8],
        [11, 10, 10, 10, 10, 11, 10, 10, 9, 10, 10, 10],
    ],
    // Minor
    [
        [-10, -10, -11, -10, -11, -10, -10, -11, -10, -11, -10, -11],
        [-9, -9, -9, -8, -9, -9, -9, -9, -8, -9, -8, -9],
        [-4, -4, -4, -3, -4, -3, -3, -4, -3, -4, -3, -4],
        [-2, -2, -2, -1, -2, -2, -2, -2, -1, -2, -2, -3],
        [2, 2, 1, 2, 1, 2, 2, 1, 2, 1, 2, 1],
        [3, 3, 3, 4, 3, 3, 3, 3, 4, 3, 4, 3],
        [8, 8, 8, 9, 8, 9, 9, 8, 9, 8, 9, 8],
        [10, 10, 10, 11, 10, 10, 10, 10, 11, 10, 10, 9],
    ],
    // Dorian
    [
        [-10, -10, -11, -10, -11, -10, -11, -10, -10, -11, -10, -11],
        [-9, -9, -9, -8, -9, -8, -9, -9, -9, -9, -8, -9],
        [-3, -3, -4, -3, -4, -3, -4, -4, -4, -4, -3, -4],
        [-2, -2, -2, -1, -2, -2, -3, -2, -2, -2, -1, -2],
        [2, 2, 1, 2, 1, 2, 1, 2, 2, 1, 2, 1],
        [3, 3, 3, 4, 3, 4, 3, 3, 3, 3, 4, 3],
        [9, 9, 8, 9, 8, 9, 8, 8, 8, 8, 9, 8],
        [10, 10, 10, 11, 10, 10, 9, 10, 10, 10, 11, 10],
    ],
    // Mixolydian
    [
        [-10, -11, -10, -10, -11, -10, -11, -10, -10, -11, -10, -11],
        [-8, -9, -9, -9, -9, -8, -9, -9, -9, -9, -8, -9],
        [-3, -4, -4, -4, -4, -3, -4, -3, -3, -4, -3, -4],
        [-2, -3, -2, -2, -2, -1, -2, -2, -2, -2, -1, -2],
        [2, 1, 2, 2, 1, 2, 1, 2, 2, 1, 2, 1],
        [4, 3, 3, 3, 3, 4, 3, 3, 3, 3, 4, 3],
        [9, 8, 8, 8, 8, 9, 8, 9, 9, 8, 9, 8],
        [10, 9, 10, 10, 10, 11, 10, 10, 10, 10, 11, 10],
    ],
    // Lydian
    [
        [-10, -11, -10, -11, -10, -10, -11, -10, -11, -10, -10, -11],
        [-8, -9, -8, -9, -9, -9, -9, -8, -9, -9, -9, -9],
        [-3, -4, -3, -4, -4, -4, -4, -3, -4, -3, -3, -4],
        [-1, -2, -2, -3, -2, -2, -2, -1, -2, -2, -2, -2],
        [2, 1, 2, 1, 2, 2, 1, 2, 1, 2, 2, 1],
        [4, 3, 4, 3, 3, 3, 3, 4, 3, 3, 3, 3],
        [9, 8, 9, 8, 8, 8, 8, 9, 8, 9, 9, 8],
        [11, 10, 10, 9, 10, 10, 10, 11, 10, 10, 10, 10],
    ],
    // Harmonic minor
    [
        [-10, -10, -11, -10, -11, -10, -11, -11, -9, -10, -10, -11],
        [-9, -9, -9, -8, -9, -9, -10, -8, -8, -9, -9, -9],
        [-4, -4, -3, -3, -4, -3, -4, -4, -3, -4, -4, -4],
        [-1, -1, -2, -1, -2, -2, -3, -2, -1, -2, -2, -3],
        [2, 2, 1, 2, 1, 2, 1, 1, 3, 2, 2, 1],
        [3, 3, 3, 4, 3, 3, 2, 4, 4, 3, 3, 3],
        [8, 8, 9, 9, 8, 9, 8, 8, 9, 8, 8, 8],
        [11, 11, 10, 11, 10, 10, 9, 10, 11, 10, 10, 9],
    ],
];

/// Semitones for each of the twelve notes, E first.
pub fn voices(interval: usize, key: usize, scale: usize) -> [i8; 12] {
    let row = |i: usize| -> [i8; 12] {
        let row = &STEPS[scale.min(5)][i];
        std::array::from_fn(|note| row[(note + 12 - key % 12) % 12])
    };
    match interval {
        0 => [-12; 12],
        3 => [-7; 12],
        4 => [-5; 12],
        9 => [5; 12],
        10 => [7; 12],
        1 | 2 => row(interval - 1),
        5..=8 => row(interval - 3),
        11 | 12 => row(interval - 5),
        _ => [12; 12],
    }
}

/// What the head has to gain on the tape for an interval, times 4096.
fn gain(semitones: i8) -> i32 {
    ((1.0 - 2f64.powf(f64::from(semitones) / 12.0)) * 4096.0).round() as i32
}

/// Remembers the last note, and looks again only when it was another.
pub struct Harmony {
    asked: Option<(usize, usize, usize)>,
    gains: [i32; 12],
    voices: [i8; 12],
    period: i32,
    /// Samples at the host's rate to units of the table.
    units: i64,
    drift: i64,
    /// The note it hears, counted from E, and what it adds.
    pub heard: usize,
}

impl Harmony {
    pub fn new(fs: f64) -> Self {
        Self { asked: None, gains: [0; 12], voices: [0; 12], period: 0, units: (UNITS as f64 * super::RATE / fs).round() as i64, drift: 0, heard: 0 }
    }

    /// Semitones it adds to the note it hears.
    pub fn voice(&self) -> i8 {
        self.voices[self.heard]
    }

    /// `period` in samples, one or more of the note's. Answers with the
    /// [`super::shifter::Way::drift`] of the second voice.
    pub fn drift(&mut self, period: i32, asked: (usize, usize, usize)) -> i64 {
        if self.asked != Some(asked) {
            self.asked = Some(asked);
            self.voices = voices(asked.0, asked.1, asked.2);
            self.gains = self.voices.map(gain);
        } else if period == self.period {
            return self.drift;
        }
        self.period = period;
        // Up by octaves, into the one that the table is for.
        let mut p = ((self.units * i64::from(period)) >> 28) as i32;
        while p > 0 && p < NOTES[12] {
            p *= 2;
        }
        let i = (1..12).rev().find(|i| p < NOTES[*i]).unwrap_or(0);
        let (a, b) = (self.gains[i], self.gains[(i + 1) % 12]);
        let g = a + (p - NOTES[i]) * (b - a) / (NOTES[i + 1] - NOTES[i]);
        self.heard = if NOTES[i] - p > p - NOTES[i + 1] { (i + 1) % 12 } else { i };
        // The original halves it and forgets the rest.
        self.drift = i64::from(g / 2) << 17;
        self.drift
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thirds in E major, sung by a string: E G#, F# A, G# B, A C#, B D#, C# E, D# F#.
    #[test]
    fn thirds_are_thirds_of_the_scale() {
        let v = voices(8, 0, 0);
        for (note, up) in [(0, 4), (2, 3), (4, 3), (5, 4), (7, 4), (9, 3), (11, 3)] {
            assert_eq!(v[note], up, "{}", KEYS[note]);
        }
        // The same in A: everything five notes further.
        let a = voices(8, 5, 0);
        for i in 0..12 {
            assert_eq!(a[(i + 5) % 12], v[i]);
        }
    }

    /// What the original's own control processor (run in emulation) answered:
    /// interval, key, scale, period in samples, and the number it sent.
    #[test]
    fn it_answers_as_the_original_does() {
        #[rustfmt::skip]
        const ANSWERS: [(usize, usize, usize, i32, i64); 52] = [
            (8, 5, 0, 556, -14942208), (8, 5, 0, 583, -14319616), (8, 5, 0, 600, -16711680), (8, 5, 0, 641, -12713984),
            (8, 5, 0, 700, -12681216), (8, 5, 0, 756, -12681216), (8, 5, 0, 802, -16875520), (8, 5, 0, 850, -13238272),
            (8, 5, 0, 901, -12681216), (8, 5, 0, 955, -12681216), (8, 5, 0, 1012, -12681216), (8, 5, 0, 1070, -16809984),
            (8, 5, 0, 1112, -14942208), (11, 0, 1, 556, -39419904), (11, 0, 1, 583, -41615360), (11, 0, 1, 600, -44761088),
            (11, 0, 1, 641, -39452672), (11, 0, 1, 700, -42467328), (11, 0, 1, 756, -44826624), (11, 0, 1, 802, -45744128),
            (11, 0, 1, 850, -40173568), (11, 0, 1, 901, -45056000), (11, 0, 1, 955, -40042496), (11, 0, 1, 1012, -39419904),
            (11, 0, 1, 1070, -39419904), (11, 0, 1, 1112, -39419904), (5, 8, 3, 556, 13828096), (5, 8, 3, 583, 13828096),
            (5, 8, 3, 600, 13828096), (5, 8, 3, 641, 13828096), (5, 8, 3, 700, 12320768), (5, 8, 3, 756, 11141120),
            (5, 8, 3, 802, 13467648), (5, 8, 3, 850, 11042816), (5, 8, 3, 901, 10682368), (5, 8, 3, 955, 13533184),
            (5, 8, 3, 1012, 10977280), (5, 8, 3, 1070, 13434880), (5, 8, 3, 1112, 13828096), (7, 3, 5, 556, -10551296),
            (7, 3, 5, 583, -9699328), (7, 3, 5, 600, -5341184), (7, 3, 5, 641, -3997696), (7, 3, 5, 700, -6029312),
            (7, 3, 5, 756, -7602176), (7, 3, 5, 802, -4489216), (7, 3, 5, 850, -7700480), (7, 3, 5, 901, -8224768),
            (7, 3, 5, 955, -4423680), (7, 3, 5, 1012, -7798784), (7, 3, 5, 1070, -8224768), (7, 3, 5, 1112, -10551296),
        ];
        let mut h = Harmony::new(crate::dsp::RATE);
        for (interval, key, scale, period, sent) in ANSWERS {
            assert_eq!(h.drift(period, (interval, key, scale)), 4 * sent, "{interval} {key} {scale} {period}");
        }
    }
}
