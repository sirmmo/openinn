# The Wheatsheaf: store art

Art for The Wheatsheaf's store pages. None of it goes into a build: `tools/wavedash.sh` and
`tools/itch.sh` upload only `wavedash/village-inn/build/`.

| File | Size | What it is for |
| --- | --- | --- |
| `cover.png` | 1920 × 1080 | Wavedash cover art (16:9). The inn at dusk, with guests at the door, and the title as its only text, as Wavedash requires. |
| `itch-cover.png` | 630 × 500 | The itch.io cover image (Edit game › Cover image). |
| `screenshot-1-day.png` | 1920 × 1080 | By day: furnishing the common room from the Furnish list. |
| `screenshot-2-evening.png` | 1920 × 1080 | The evening: the door open, guests at the bar, the tables and the beds, one guest's needs. |
| `screenshot-3-market.png` | 1920 × 1080 | The market stall: resources, actions and people to hire. |
| `screenshot-4-cheer.png` | 1920 × 1080 | The Cheer layer over the inn: where lanterns, music and the bards reach. |

All are rendered from the game itself (its models, in the browser) with Playwright. The covers'
evening sky, trees, flowers and lamps are added for the picture only, from the same models
(`web/models/village/`); the screenshots are the game as it plays, an endless inn on its
eighteenth day.

The preview video (Wavedash needs one to publish) is a recording of a scripted first day and
evening, 1280 × 720, 22 s, WebM (VP8): digging and furnishing, the door opening and guests
coming in, the market stall. It is kept out of the repository for its size. To make an MP4 from
it: `ffmpeg -i the-wheatsheaf-preview.webm -c:v libx264 -pix_fmt yuv420p -movflags +faststart
the-wheatsheaf-preview.mp4`.
