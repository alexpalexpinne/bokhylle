# Public website

The hosted website is [bokhylle.com](https://bokhylle.com), with the isolated
demo at [demo.bokhylle.com](https://demo.bokhylle.com).

This page shows a shelf of real sample covers, lets visitors compare a fictional household’s shelves, and offers Library, Home and Reader previews. The three previews remain readable without JavaScript. With JavaScript, the tabs support the arrow keys, Home and End. The closing example follows an approval from the adult profile to the child’s shelf. The site uses plain HTML, CSS, JavaScript and local fonts.

## Preview locally

From the repository root:

```sh
python3 -m http.server 8082 --bind 127.0.0.1 --directory website
```

Open <http://localhost:8082>. The demo buttons point to port 8081 on the same
host. Follow the [demo guide](../demo/README.md#local-preview) to start a local
demo. The source site otherwise assumes `https://demo.<main domain>` when
served from a public domain.

## Refresh the previews

The household-sharing explainer uses a fictional five-book household. It shows
available books separately from the selected reader's private personal shelf,
drawn as a card drawer whose cards point to books rather than copies. Shelf signs
use the app's shared and private glyphs; the child Library view contains only
assigned books. Its controls and lists are shared with the optional guide in
the app's Help page. The website sets `data-drawing="false"`, so only Help and
the README preview show the drawing. JavaScript enhances ordinary explanatory
text, and motion occurs only after reader selection.

Regenerate it with `node scripts/illustrations/build-household-bookcase.mjs`.
With the local website on port 8082, run
`node frontend/scripts/capture-bookcase.mjs` to refresh its desktop and phone
previews in `docs/media/`. The capture restores the drawing that the website
hides. See the [drawing notes](../scripts/illustrations/README.md)
for sources and licensing.

Home, household library, and EPUB reader previews use the isolated demo's
selected Standard Ebooks editions and their actual covers. The reader opens
*Dracula* in **Paper**, matching the other public screenshots. Keep the
[edition and artwork rights review](../demo/RIGHTS.md) with these assets.

Build the frontend and start the [local demo](../demo/README.md#local-preview). Check the exact catalogue with `python3 demo/prepare.py --verify --current`. After the scan has indexed all 26 books, run the capture from the repository root.

```sh
pnpm -C frontend install --frozen-lockfile
pnpm -C frontend build
node frontend/scripts/capture-website.mjs
```

The script requires Chrome and the frontend's installed dependencies. Set
`BOKHYLLE_DEMO_BASE` if the local demo is not at `http://127.0.0.1:8081`.
It checks that demo mode is enabled before entering as an adult, waits for
fonts and covers, and captures desktop and phone views. It saves the three 320 px cover JPEGs for the opening shelf directly from the sample catalogue. It updates both
`assets/demo-{home,library,reader}*.png` and the matching files in
`../docs/media/`, so the website and README show the same app and books.
To refresh just the readers, run `node frontend/scripts/capture-reader.mjs`
against the same demo.

Check every resulting image before committing it. Keep Paper as the canonical
public appearance. Use a local isolated demo; never point the capture at a
household installation.

The closing **A book for the next reader** section shows the demo profile picker. Refresh the adult owl and child fox from the
local isolated demo:

```sh
node frontend/scripts/capture-demo-entry.mjs
```

This updates the matching README and website images at 1280 × 800, like the
household sign-in. Set `BOKHYLLE_DEMO_BASE` when the demo is not on loopback
port 8081. The script refuses ordinary household installations.

The separate household sign-in and other detailed feature illustrations in the docs use fictional data from `capture-docs.mjs`. That script leaves the demo-based Home, library, and reader
assets alone.

The site uses the app's Paper palette and bookshelf mark. Keep
`assets/bokhylle-icon.svg` in sync with
`frontend/public/brand/bokhylle-icon.svg` when changing the brand.

## Publish the static site

Build into a new directory with the actual HTTPS demo address:

```sh
python3 website/build.py --demo-url https://demo.example.com --output /tmp/bokhylle-website
```

Serve that directory through an HTTPS web server. Do not serve the repository
root; it can contain ignored local configuration and data. The
[Caddy example](../demo/Caddyfile.example) serves the website and forwards a
separate demo domain to its loopback port. The [publishing guide](../docs/publishing.md)
covers release checks and hosting.
