# EOSIA Hesper, brand identity

**Status: the product name Hesper and the logo are final, approved 26 Dec 2026.** The project name EOSIA Venus and the app names are still proposals.

- **Product:** EOSIA Hesper. **Project, internal until launch:** EOSIA Venus. **Apps:** Hesper Home (host), Hesper Away (client). Replaces the working title NEXUS PC.
- **Idea:** Hesper (evening star, son of Eos) and Phosphorus (morning star) are one planet seen from two places, like one computer used from two places.
- **Logo (final):** two flat bars and one dot make the H; the other letters are Hanken Grotesk Medium. The logo has no bar: the app draws it when connected. An earlier version, not for use, with EOSIA's line letters, is in `logo/v1-lines`.
- `logo/svg`, `logo/png`: logo files. `posters/`: four A4 posters, 300 dpi. `tokens.css`: colours and fonts. `site/`: the brand page.
- **Poster series "One light"** (`posters/one-light`): ten 3D posters. Each scene has one idea and is lit by the dot of the logo. The words are in `src/posters/poster.html`, the scenes in `src/posters/scenes.py`. Rebuild: `node src/posters/build.mjs <folder> --pdf` (needs Blender 5.2, Chrome, and Python with Pillow and NumPy). The folder holds screen copies; the A3 print files are made by that command.
- `docs/SPEC.md`: product and technical specification, v1.1.
- `docs/OPEN-OR-CLOSED.md`: open source or closed, compared. Decided: open source.
- `docs/test/`: test plan for Sunshine, Moonlight and Tailscale, and `record.ps1` to record results. First findings: `docs/test/RESULTS.md`.
- Rebuild logos and posters: `node src/build.mjs` (needs Chrome). `node src/build.mjs logo` or `posters` for one part. Page posters are JPG copies, 1000 px wide.
- Open: legal trademark search; French sound-alike "Esper"; Arabic lines need a strong reader. Not published.

Fonts: Hanken Grotesk and IBM Plex Sans Arabic (SIL Open Font License).
