# Visual verification

The four main screens were built from four design images of 1678 x 937 pixels. The images are private and are not part of this repository, so the evidence here consists of captures of NEXUS, measured positions, and similarity figures.

## Method

1. Edges, colours and type were measured in the designs ([specification](../VISUAL_SPEC.md)).
2. The release build of the desktop application was opened at 1678 x 937. Its requests to the core were answered with fixed demonstration data matching the designs. The application itself was not changed.
3. Each screen was captured and compared side by side, as an overlay, as a difference image, and by region with SSIM and mean colour error (`tests/visual/compare.py`).
4. Differences were corrected and steps 2 and 3 repeated. There were six rounds.
5. 48 panels and controls were compared by coordinates (`tests/visual/geometry.mjs`).

## Result

| | |
|---|---|
| Position of 48 panels and controls | all within 2.2 px, see [geometry.md](geometry.md) |
| Mean colour error per region | at most 8 of 255 levels, mostly 0 to 5 |
| SSIM, whole screen | Dashboard 0.72, Assistant 0.76, System 0.74, Activity 0.72 |
| Missing sections | none |

SSIM is far below 1 although the screens look alike. It punishes sub-pixel differences in small text, and the designs are generated images with painted texture, blurred lettering and irregular line art that vector drawing does not repeat. **This is a close match, not a pixel-perfect copy.** Figures per region are in `metrics.json`.

The folders hold the captures of each screen. `application.png` comes from the desktop executable, whose colours pass through the display profile of the test computer. `reference-size.png` is the same interface in a neutral browser.

## Since version 1.1

The captures and SSIM figures are from version 1.0. Version 1.1 changed three things on purpose: the Assistant has a voice switch, so its message field is 28 px narrower and the box beside it 28 px wider; icons that did not show their meaning were redrawn; and the greeting uses the name once one is set. The other 46 positions still lie within 2.2 px.

## Differences that remain

**All screens.** Minimise, maximise and close were added above the status pill, since the designs show no window controls. The typeface is DINish, the closest free match. The profile icon is a plain figure.

**Dashboard.** Land masses, specks and rim texture of the globe differ in detail, and the globe is about 3% smaller. Gauges show true angles, while the painted arcs do not match their own percentages (12% is drawn as about 15%). Timeline marks all use a check mark.

**Assistant.** Copy errors in the design ("liike", "GENERATES") are not repeated. Three faint, unreadable ornaments beside the model details are left out.

**System.** Unreadable axis labels and panel emblems were replaced by legible ones. The activity chart has a range selector, and the Battery command shows a battery where the design shows a bin.

**Activity.** Two small buttons, filter and export, were added beside the live indicator. The first event has a target emblem in place of an unreadable one.
