# NEXUS visual specification

Measured from the four supplied references (all 1678 x 937) with edge detection and pixel sampling, not by eye.
The references themselves are private and are not stored in this repository.

## Canvas and shell (px at 1678 x 937)

| Element | x | y |
|---|---|---|
| Header, logo block | 17-304 | 5-86 |
| Header, clock frame | 704-960 (top), 690-985 (bottom) | 5-76 |
| Header, search | 1168-1430 | 20-58 |
| Header, bell / settings / profile centres | 1468 / 1515 / 1559 | 39 |
| Header, status pill | 1588-1661 | 21-57 |
| Sidebar | 17-284 | 94-916 |
| Navigation rows | 17-274 | 114 + 54n, height 49 |
| "Conversations" label baseline row | 39-263 | centre 360 |
| New conversation button | 33-268 | 389-430 |
| Conversation rows | 30-271 | 444 + 56n, height 54 |
| Sidebar footer rule | 34-266 | 855 |

## Screens

| Screen | Panel | x | y |
|---|---|---|---|
| Dashboard | Hero | 303-1245 | 94-385 |
| | Activity feed | 1260-1660 | 95-440 |
| | Resource cards (4) | 304-480, 493-661, 673-841, 854-1021 | 402-617 |
| | Mission timeline (notched) | 1033-1660, tab ends 1246 | 402-617, shoulder 453 |
| | System monitor / Quick commands / Recent | 303-832 / 844-1239 / 1254-1660 | 629-842 |
| | Command bar | 303-1660 | 856-919 |
| Assistant | Main frame | 300-1270 | 94-905 |
| | Chat well | 324-1245 | 172-794 |
| | Input bar / field / shortcut box | 316-1254 / 399-1041 / 1051-1245 | 811-891 / 823-879 |
| | Core status / Stats / Actions | 1286-1659 | 94-441 / 452-694 / 701-886 |
| System | Monitor / Statistics | 300-1126 / 1142-1659 | 94-457 |
| | Activity / Information / Hardware | 301-905 / 921-1295 / 1310-1659 | 472-723 |
| | Logs / Quick commands | 301-1067 / 1083-1659 | 739-911 |
| Activity | Main frame | 303-1241 | 93-915 |
| | Event cards | 440-1218 | pitch by content, 9 px gap |
| | Feed / Logs / Actions | 1262-1660 | 93-446 / 458-666 / 679-883 |

## Panel construction

- Hairline border about 1.3 px. Corners are chamfered 6.5 px, not rounded.
- Bright corner bracket runs 18 px along each edge, then a 1.5 px gap, then the dimmer edge.
- Inner accent tick offset 5 px inside selected corners.
- Edges carry a longitudinal luminance gradient (brighter towards corners and header centre).

## Sampled colour

| Token | Value | Sampled from |
|---|---|---|
| bg | #010717 to #000a1b | window margins |
| panel | #000e20 | feed, timeline, cards |
| raised | #01162f | command buttons |
| message | #001b3a | assistant bubbles |
| selected | #012e5a to #002952 | active rows |
| edge / corner | #2f587f / #3d76a5 to #5fb4f0 | panel borders |
| cyan | #51e6ff | wordmark |
| title blue | #95cafe | hero heading |
| title pale | #c3e7ff | dashboard headings |
| text / secondary / dim | #cfdff5 / #86a8d4 / #768eac | body copy |
| CPU / memory / storage / battery | #1498f6 / #22f2f9 (card #14e8d4) / #9769fe / #62f4af | gauge arcs |
| online | #37e4a0 | status |
| orange | #ff8a2a | command event |

## Typography

Candidate families were rendered and correlated against reference crops. **DINish** (SIL OFL) reproduces the body and
heading letterforms; **DINish Expanded** the clock, wordmark and gauge numerals; **JetBrains Mono** the log timestamps
and the system information table.

## Deliberate departures

- Window controls (minimise, maximise, close) do not exist in the references. They sit in the empty strip above the status pill.
- A few reference glyphs are illegible image artefacts (chart axis labels, some panel emblems). Legible equivalents are drawn instead.
- Reference copy errors ("liike", "GENERATES") are not reproduced in the product.
