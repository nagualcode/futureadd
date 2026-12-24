# The engineering record

What each part is based on, and how sure we are of it.

| Tag | Meaning |
|---|---|
| **[DUMP]** | Read from a firmware analysis: [rp500-audiodna-re](https://github.com/CaioCastelloBranco/rp500-audiodna-re) (MIT), commit `2149073` |
| **[SCH]** | From the published network of a classic circuit |
| **[INFER]** | Inferred from those plus the physics |
| **[DESIGN]** | Where the information ends: a musical decision |

## What the reference gives, and what it does not

The analysis recovers the **host** side of a guitar processor of the late 2000s: the list of its 104 parameters in order, its preset records, its amplifier and cabinet lists and how they pair up, and how the host talks to the audio chip. It says plainly that the chip's own program was never read: there is no microcode, no filter coefficient and no impulse response in it, and no recording of the unit.

So FutureAdd takes the **architecture** and not the sound sample for sample. Nothing here has been compared with a real unit. No code, table or text of the analysis is copied; names and numbers below are facts it reports.

| Structure | Source | Here |
|---|---|---|
| Blocks: wah, compressor, stomp, amp with its own three-band EQ, cabinet, EQ, gate, one modulation effect that can go before or after, delay, reverb, two LFOs | **[DUMP]** parameter table, 104 slots | The same blocks and nearly the same controls. One LFO (Tide), not two |
| Gate first in the line | **[DESIGN]** | The table lists it after the EQ; the order in the signal is not established |
| Delay with level, feedback, ducker, and time | **[DUMP]** `DEL_*` | The same, plus tone and host sync **[DESIGN]** |
| Reverb with level, decay, damping, pre-delay | **[DUMP]** `REV_*` | The same |
| Cabinets are **parametric models, not impulse responses** | **[DUMP]** no coefficient table exists in the image | Cabinets here are filters too: a high-pass resonance, six bumps, a fourth-order top |
| Which cabinet goes with which amplifier | **[DUMP]** observed pairs | Used as a guide for the presets |
| Values, ranges and curves of every control | not in the reference | **[DESIGN]** |

## Stage by stage

| Stage | Model | Tag |
|---|---|---|
| Tone stack | The treble-middle-bass network solved in full, third order, bilinear, at the oversampled rate. Five sets of parts. Checked against a nodal solution of the same network to 1e-6 | **[SCH]** |
| Valves | One to three static stages, biased off centre, each inverting the next, coupled by a high-pass and capped by a low-pass | **[INFER]** |
| Power stage | One saturator whose drive falls with the current drawn, 45 ms | **[INFER]** |
| Stomps | Filter, shaper, filter. Eight sets | **[INFER]** |
| Cabinets | See above. The microphone moves the top, the presence bump and the lowest bump | **[DESIGN]** |
| Oversampling | 4x at 44.1 and 48 kHz, 2x at 88.2 and 96, none above; polyphase elliptic half-bands | **[DESIGN]** |
| Delay | Third-order reads. Tape kinds glide when the time moves, the others cross-fade | **[DESIGN]** |
| Reverb | Eight lines, Hadamard feedback, four diffusers. The spring is 56 stretched all-passes and a loop. Bloom feeds an octave up back into itself | **[DESIGN]** |
| Levels | Each amp and stomp is levelled by a table measured with the test guitar in `src/hand.rs` | measured |

The test guitar, voice and keys are synthetic. Levels set with them will be off for a very hot or very weak pickup; that is what In is for.
