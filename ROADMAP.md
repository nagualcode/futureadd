# Roadmap

Written December 2026, for 0.2.0.

## Decisions

| | |
|---|---|
| What it is | Ten effects of one guitar processor, one at a time, as in the original. Two instances if you want two |
| Fidelity | The original's program is the judge. Constants are its own; nothing was tuned by taste or by ear |
| Whole numbers | Only in the ear of the shifter, where single decisions are heard. Everything else is floating point |
| Component code | `aufx FtAd JdSn`, the same as 0.1.0, which was another plug-in. Projects of 0.1.0 open this one as new |
| Platforms | Mac only: Audio Unit v2, and an AUv3 inside its own app. Apple Silicon and Intel |
| Layouts | Wide, Tall, Strip, from 480 x 380 |

## Waiting for a decision of the owner

- [ ] The overflow in the meter of Talk (README, *left out*). Three lines, if it is wanted. One word in sixty differs in loud playing; many more with `Sense` at 100% and a held note.
- [ ] The murmur of Chance, −75 dBFS and less. Whole numbers instead of floating point in one filter.
- [ ] AUv2 and AUv3 carry the same codes; which one should a machine have?

## Missing

- [ ] **A comparison with a real unit.** The README says how. Everything here agrees with the original's program; that we read the program rightly is deduced.
- [ ] The level at which Talk expects a guitar, from the same afternoon.
- [ ] Listening. It has been measured far more than it has been heard.
- [ ] How often the original looks up the note in Harmony.
- [ ] Signing with a Developer ID, and notarisation. Until then `install.sh` is needed.
- [ ] VoiceOver over the canvas. The parameters are there for the host; the drawing is silent.
- [ ] Saving presets inside the editor. Hosts save their own.
- [ ] A window that can be resized in the Audio Unit v2. The framework pins it.

## Not planned

- The amplifiers, cabinets, distortions, delays and reverbs of the same box. Their programs are in the part that nobody has read.
- iPad and iPhone.
