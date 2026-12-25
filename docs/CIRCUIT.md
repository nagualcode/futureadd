# The engineering record

What each part is based on, and how sure we are of it. The README says it in words; this is the evidence.

| Tag | Meaning |
|---|---|
| **[DUMP]** | Read from the original's own program or tables |
| **[HOST]** | What its control processor sent when a knob was turned, in emulation |
| **[MEASURED]** | Measured here, on the bench of numbers |
| **[INFER]** | Deduced; nothing contradicts it |
| **[DESIGN]** | Ours |

## The original

A guitar processor of the late 2000s, 44.1 kHz. A public analysis of its firmware exists ([rp500-audiodna-re](https://github.com/CaioCastelloBranco/rp500-audiodna-re), MIT), and version 0.1.0 of this plug-in was built on what it reports: the list of the parameters, and that the program of the signal processor had never been read. For 0.2.0 it was read: 3068 instructions of 64 bits, of which the ten effects use some 520, and the tables that go with them.

Nothing of the maker's is in this repository: no program, no file, no recording. What is here is what the programs *do*, written again, and single constants with a comment that says what each of them is. The names of the original are trademarks of their owners and appear only in this table, so that the next engineer finds his way:

| Here | In the original's menu | Its program starts at |
|---|---|---|
| Bend | Whammy | `807` |
| Shift | Pitch | `807` |
| Detune | Detune | `807` |
| Harmony | Harmony | `807` |
| Yawn | YaYa | `663` |
| Spiral | AutoYa | `663` |
| Talk | Synth Talk | `663` |
| Lamp | Unovibe | `a45` |
| Steps | Step Filter | `967` |
| Chance | Sample/Hold | `967` |

Four programs, ten effects. **[DUMP]**

## The chain of evidence

1. **The program.** Out of the update file, which is neither packed nor encrypted. **[DUMP]**
2. **The instructions.** One multiplication, one addition, two moves and a condition each, in fixed point: 1.0 = 2²⁸, registers of 64 bits with 28 more behind that, numbers up to ±8. No document says so. **[INFER]** Marks of a right reading: no instruction in the ten effects is left unexplained; a shift by an octave gives 440.03 Hz for 220 with the rest ≤ −51 dB, +7 semitones 329.65 Hz; the detector gives whole multiples of the period; modules find each other's state in memory where the pointers leave them.
3. **An interpreter** of these instructions runs the original program on any sound, with everything the effects touch: turning memory, slots of the outside memory, hardware loops, conditions. It is the judge of everything below. **[MEASURED]**
4. **The knobs.** The control processor is an 8051. It was emulated, each knob of each effect turned over its 100 positions, and what it wrote into the signal processor's memories recorded. For Harmony, which asks back, the emulation was given periods as answers. **[HOST]**
5. **The code here**, written from the listing, in the program's order, then made faster. Compared with 3.

Misreadings found on the way, for whoever looks for the next one: the first operand `c` is *times two* and not *absolute value* (it hid behind a conditional negation in the next line); store source 7 is the low half of register A and not of the last product; the comparisons look at 28 bits and not at the whole register, so that 0 ≤ r < 1 last bit counts as zero.

## Agreement

Settings thrown by dice, stereo in, the whole engine with dry sound and mix, 44.1 kHz, single precision. Difference in dB below the original's output.

| | Runs | Difference, best … worst | The same in dBFS, at most |
|---|---|---|---|
| Bend | 40 | −148.3 … −134.2 | −165 |
| Shift | 40 | −147.6 … −133.5 | −165 |
| Detune | 40 | −152.7 … −142.1 | −169 |
| Harmony | 40 | −150.3 … −138.0 | −166 |
| Yawn | 40 | −122.7 … −103.7 | −134 |
| Spiral | 40 | −111.9 … −70.4 | −97 |
| Talk | 40 | −129.6 … −91.8 | −127 |
| Lamp | 40 | −98.6 … −74.4 | −101 |
| Steps | 40 | −101.4 … −87.9 | −117 |
| Chance | 40 | −57.3 … −32.4 | −75 |

Steps and Chance are compared from half a second on (see below); Yawn, Spiral and Talk after a quarter of a second of silence, in which the original fades in. Four sounds, ten settings each.

Before that, by itself:

* The shifter's ear: 15 inner values (levels, thresholds, peaks, distances, votes, position of the head) equal bit for bit on guitar, chord, bass, voice, noise, drums. **[MEASURED]**
* Harmony: 52 answers of 52 equal to the last bit, 12 keys, 84 rows of semitones. **[HOST]** In the tests of `harmony.rs`.
* Lamp and Chance in whole numbers: equal bit for bit. What is left in floating point is the original's own rounding. **[MEASURED]**
* `dsp/golden.rs`: 14 settings, three windows of 16 samples each. The test signal is made of whole numbers and described there, so that it can be made again anywhere.

## Bend, Shift, Detune, Harmony (`shifter.rs`)

| What | Value | Tag |
|---|---|---|
| Speed of the head | word = (1 − ratio)/4, cut to 28 bits | **[DUMP]** **[HOST]** |
| Bend: ends of the treadle, semitones | 0/+12, 0/+24, 0/−2, −2/0, 0/−5, 0/−12, 0/−24, 0/−36; with the dry sound +3/+4, +2/+4, +4/+5, +5/+7, +7/+12, 0/+12, 0/−12, −12/+12 | **[HOST]** |
| The treadle mixes the two words | not the two pitches | **[DUMP]** |
| Mix | wet = min(1, 2v), dry = min(1, 2 − 2v) | **[HOST]** |
| Detune | ±24 cents in steps of 1; wet 2⌊v/4⌋/99, 0.485 at most; dry 1 | **[HOST]**, steps left out **[DESIGN]** |
| Ear: level | input × 0.07 × 8, clipped, y = 2x(1.6 − 0.55x²) | **[DUMP]** |
| Ear: band | one level, low-pass 959 Hz, high-pass 120 Hz, second order | **[DUMP]** |
| Ear: automatic level | towards 0.0017, −0.719 a sample | **[DUMP]** |
| Ear: what it looks at | wave × its own fall | **[DUMP]** |
| Peaks | fade 0.99974 a sample for 298 samples, then 0.99504; a new one from 0.902 of the last | **[DUMP]** |
| Lists | 16 distances for either polarity; the shortest that repeats, 8 samples of grain, 11 of doubt, others than 1, 2, 4, 8 long pay | **[DUMP]** |
| Lengths used | 556 … 1113 samples, doubled until they fit; 1070 when in doubt | **[DUMP]** |
| Splice | straight cross-fade, 367 samples | **[DUMP]** |
| Between two samples | a straight line. So is ours | **[DUMP]** |
| Harmony | listens 749 samples ahead; the box looks up the note | **[DUMP]** |
| Harmony: table | 13 nodes, 12 cents flat of a tuning fork, a straight line between; result cut to 1/8192 | **[HOST]** |
| Harmony: how often it asks | every 16 samples | **[DESIGN]**: in the box, whenever the control processor comes round |

At other rates lengths are scaled and the filters moved by a bilinear transform to 44.1 kHz and back. **[DESIGN]**

## Yawn, Spiral, Talk (`comb.rs`, `mover.rs`)

| What | Value | Tag |
|---|---|---|
| Loop | z[n] = in[n] + g·e^(jφ)·z[n − M], out = 2.63 · re z, half of it to either side | **[DUMP]** |
| M | delay + 2, delay = 2 … 51 | **[DUMP]**; the two more samples are the way into the memory and out **[INFER]**, and all nine places that use it agree |
| Before it | first-order high-pass, 140 Hz | **[DUMP]** |
| Cosine and sine | a triangle bent by x(1.5 − 0.5x²) | **[DUMP]** |
| Yawn: angle | 8(p − 0.5), 16 being once round | **[HOST]** |
| Spiral: clock | 4v Hz | **[HOST]** |
| Both: gains | loop 0.25 + 0.58v, turned the other way round (−1); in 1 − loop/2 | **[HOST]** **[DUMP]** |
| Talk: gains | loop 0.83, in 0.585; "yeah" is turned the other way round | **[DUMP]** |
| Talk: ends of the way | two tables of 100, among them four odd words of −1, kept | **[HOST]** |
| Talk: level | \|2 · (8 · 0.1259 · 8 · x)\|, clipped at 8; the loudest of 3704 samples is kept | **[DUMP]** |
| Talk: a word begins | when a peak is over the last one kept by 4.8(1 − v) | **[DUMP]** **[HOST]** |
| Talk: back to the start | the whole way in 5 ms, then up | **[DUMP]** |
| Talk: speeds | 8 / ((0.1 + 1.9v)·44100), 8 / ((0.1 + 4.9v)·44100), cut to 28 bits: all 200 words | **[HOST]** |
| A change of size | 2 ms from one length to the other | **[DESIGN]**: the original jumps |
| Lengths that are not whole | Thiran all-pass, second order, only at other rates | **[DESIGN]** |

A fault of the original, not copied: the level is clipped at ±8 and then a negative one is turned round. −8 has no opposite in 32 bits and stays −8, so a downward peak over −6.1 dBFS reads as less than anything for that sample. Heard, if at all, as a word that begins some milliseconds late.

## Lamp (`lamp.rs`)

| What | Value | Tag |
|---|---|---|
| Clock | 0.5 + 6v Hz, a triangle bent by x(1.5 − 0.5x²) | **[HOST]** **[DUMP]** |
| Depth | v^0.4, a table of 100 | **[HOST]** |
| Brightness | 0.5 + 0.325a + 0.175a⁷ | **[DUMP]** |
| Filters | four, first order; b0, b1, a1 each a parabola of the brightness | **[DUMP]** |
| Dry | 1 for chorus, 0 for vibrato | **[HOST]** |
| Between two looks at the lamp | a parabola through three points of every 16 samples; −74 dB or better against every sample | **[DESIGN]** **[MEASURED]** |

## Steps, Chance (`steps.rs`)

| What | Value | Tag |
|---|---|---|
| Dice | x ← 1666681x + 1013904223 mod 2³², kept four bits further down than one expects | **[DUMP]** |
| Throw | u = ½ + ½(¾ · dice ± ⅛), the sign turning every time; for Steps place = reach · u⁸ | **[DUMP]** |
| Rate, reach | 1 + 9v a second, 0.3 + 0.7v | **[HOST]** |
| Filter | band-pass; its three numbers mixed between two sets of constants | **[DUMP]** |
| Steps | 723 Hz … 6.4 kHz, Q 1.9 … 3.7, jumps | **[MEASURED]** |
| Chance | place = reach · min(1, 4u⁸); 65 Hz … 3.9 kHz, Q 12 … 68, slides 9 ms | **[DUMP]** **[MEASURED]** |
| Chance: mix | 0.808 wet, 0.192 dry, no knob for it | **[HOST]** |
| The top set of constants | the original walks up to it slowly after it was chosen and comes to rest 3 millionths short. Ours starts at rest | **[DUMP]** |

## Around them (`engine.rs`)

| What | Here | Original |
|---|---|---|
| In | (L + R)/2 to the effect, L and R to the dry sound | the same **[DUMP]** |
| Knobs | 4 ms time constant, looked at every 16 samples | a straight line of 264 samples, 100 positions **[DUMP]** **[HOST]** |
| Choosing an effect | 8 ms down to the bare sound, 8 ms up; the tape goes on underneath | the effect fades in over 1102 samples **[DUMP]** |
| Full | 8.0 | 8.0 **[DUMP]** |
| Blend, Out, sleep, mute | **[DESIGN]** | |

## Levels and presets

The first preset of every effect is where the original puts its knobs when the effect is chosen **[HOST]**; only Out is ours. The others are ours. All sixty are as loud as the guitar in `src/hand.rs` without the plug-in, within a decibel, K-weighted **[MEASURED]**. That guitar is made of arithmetic. A real one will differ, which is what Out is for.
