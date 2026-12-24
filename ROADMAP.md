# Roadmap

Written December 2026.

## Decisions

| | |
|---|---|
| Platforms | Mac only for now: AUv3 inside its own app, Apple Silicon and Intel |
| Layouts | Wide, Tall, Strip, from 480 x 380 |
| Name of the component | `aufx FtAd JdSn` |

## Missing

- [ ] Run the cross-built Audio Unit v2 on a Mac: `auval`, then a DAW. It has only been checked from outside.
- [ ] AUv2 and AUv3 carry the same codes; decide which one a machine should have.
- [ ] Signing with a Developer ID and notarisation. Until then `install.sh` is needed.
- [ ] VoiceOver over the canvas (the parameters are there for the host, the drawing is silent).
- [ ] A second Tide.
- [ ] iPad and iPhone.
- [ ] Listening tests against real amplifiers. Everything so far is measured, nothing has been heard.
- [ ] Preset saving inside the editor (hosts save their own).
