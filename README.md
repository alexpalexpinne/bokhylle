<p align="center">
  <img src="docs/media/banner.svg" alt="Bokhylle — your household library" width="100%">
</p>

<p align="center">
  <a href="https://github.com/alexpalexpinne/bokhylle/actions/workflows/ci.yml"><img src="https://github.com/alexpalexpinne/bokhylle/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-a3461f" alt="AGPL-3.0-only license"></a>
  <img src="https://img.shields.io/badge/status-public%20beta-56624a" alt="Public beta">
</p>

**One library at home. A shelf for each reader.** Bokhylle is a self-hosted household library. Read your EPUBs, PDFs and comics in the browser. Choose what to share and which books your children can open.

<p align="center">
  <a href="https://demo.bokhylle.com">Explore the demo</a> · <a href="#start-with-docker-compose">Install with Docker Compose</a> · <a href="https://bokhylle.com">Visit the website</a>
</p>

**Try it with a child profile.** Enter the demo as **Adult reader**, approve *Black Beauty* from the bell, then switch to **Child reader** and open it. The demo uses 26 sample classics and simulates acquisition and delivery. Visitor changes are temporary.

**Open your own first book.** [Start the server](#start-with-docker-compose), put one EPUB, PDF or CBZ in `data/library`, choose **Scan library**, then **Read in Bokhylle**. You can set up discovery sources and reader delivery later.

<p align="center">
  <img src="docs/media/home-desktop.png" alt="Bokhylle Home in Paper, featuring a classic and varied recommendations from the isolated demo library" width="100%">
</p>

The previews show the isolated demo's selected classics and their covers from [Standard Ebooks](https://standardebooks.org). See the [edition and artwork rights review](demo/RIGHTS.md).

## A library for everyone at home

- **Keep a personal shelf.** Share a book or keep it private. Each reader has their own interests, likes, progress and suggestions on Home.
- **Choose books for children.** Assign titles and decide who can browse or request more. Public catalogue search is not age filtered.
- **Find your place.** Search the whole collection, return to the same filter choices and continue the exact edition you started.
- **Read your way.** Read in a browser, download a file, send to an email-capable reader or connect an app via OPDS or KOReader sync.
- **Follow a series.** Mark a volume finished to see what's next. Review questionable imports and correct series order without editing files.
- **Add optional services.** [Discover and request books](docs/getting-started.md#discover-and-personalise), [choose a version](docs/getting-started.md#choose-a-download-version), or [connect an assistant](#connect-an-assistant-with-mcp).

<details>
<summary>See the library and browser reader</summary>

<p align="center">
  <img src="docs/media/library-desktop.png" alt="The demo's household library in Paper, showing selected classics with their edition covers" width="100%">
</p>

<p align="center">
  <img src="docs/media/reader-desktop.png" alt="Reading Dracula in the browser with Paper colors and EPUB display settings" width="100%">
</p>

<p align="center">
  <img src="docs/media/library-mobile.png" alt="The demo library on a phone" width="280">
  <img src="docs/media/reader-mobile.png" alt="Reading Dracula in Paper on a phone" width="280">
</p>

</details>

<details>
<summary>See the demo profile picker</summary>

The isolated demo offers an Adult reader with an owl profile mark and a Child
reader with a fox. Choose either without a password. The same mark stays with
the sample account after entering or switching profiles.

<p align="center">
  <img src="docs/media/demo-entry-desktop.png" alt="The demo's adult and child reader choices with their owl and fox profile marks" width="100%">
</p>

</details>

<details>
<summary>See how household sharing works</summary>

The website and Help include an interactive example household; Help also
shows it as a drawing. Choose an adult
or child to compare available books with their personal shelf. The example uses
fictional profiles and books.

<p align="center">
  <img src="docs/media/household-sharing-desktop.png" alt="An example household bookcase showing Mira’s available books and separate personal shelf" width="100%">
</p>

</details>

<details>
<summary>See the book page</summary>

Choose an edition, read in Bokhylle or send it to your reader. Use **More** to download the file. Book owners can change sharing from the book page. While a download is in progress, the requester can schedule a send to their reader. The books in these examples are fictional.

<p align="center">
  <img src="docs/media/book-detail-desktop.png" alt="A downloaded fictional book with reading actions and a quiet sharing status" width="100%">
</p>

<p align="center">
  <img src="docs/media/book-detail-mobile.png" alt="A downloaded fictional book with an evenly spaced mobile toolbar" width="280">
  <img src="docs/media/book-pending-mobile.png" alt="A fictional book downloading with progress and Send when ready" width="280">
</p>

</details>

<details>
<summary>See the version chooser</summary>

Review the proposed copy and use Change version for alternatives. These previews use fictional books and releases.

<p align="center">
  <img src="docs/media/version-choices-desktop.png" alt="A compact proposed version of a fictional book with Change version for alternatives" width="100%">
</p>

Choose a file to return to the book, then select **Get** to start the download.

<p align="center">
  <img src="docs/media/version-picker-desktop.png" alt="A separate picker with matching versions and labelled possible matches" width="100%">
</p>

Get &amp; send opens reader setup when no reader is saved. The same saved
readers are available in Profile.

<p align="center">
  <img src="docs/media/reader-setup-desktop.png" alt="Adding a reader before getting and sending a fictional book" width="100%">
</p>

<p align="center">
  <img src="docs/media/reader-setup-mobile.png" alt="Reader setup from the Get and send action on a phone" width="280">
</p>

</details>

## Start with your books

One Rust server serves the app and its API. SQLite stores metadata, accounts and reading state. Your books stay in the configured library directory. You can also import from a watch folder or [connect other services](docs/getting-started.md#optional-acquisition-services).

The [local demo guide](demo/README.md) explains how to run the sample installation in isolation.

## Connect an assistant with MCP

Bokhylle supports the **Model Context Protocol (MCP)**, so a compatible AI assistant can work with your library. Ask it to find a book, show your shelf, or check what you have started reading. With write access, it can also get or request books and send an available book to your configured reader.

Each connection uses a token tied to one profile. Choose read-only or read & write access; that profile's permissions and child access rules still apply. See [assistant setup](docs/getting-started.md#connect-an-assistant-with-mcp) to create a token and connect your client.

## Start with Docker Compose

You need Docker with the Compose plugin and a Unix-style shell. Start with a fresh config directory; existing book files can be scanned into it. To start a new installation:

```sh
git clone https://github.com/alexpalexpinne/bokhylle.git
cd bokhylle
cp .env.example .env
mkdir -p data/config data/library data/downloads
printf '\nBOKHYLLE_UID=%s\nBOKHYLLE_GID=%s\n' "$(id -u)" "$(id -g)" >> .env
chmod 600 .env
chmod 700 data/config
```

Set a unique `BOKHYLLE_ADMIN_PASSWORD` of at least eight characters in `.env`. The first administrator is created only while the database has no users. The commands above use your current non-root user's UID/GID so the container can write the mounted directories. If you use a different owner, set `BOKHYLLE_UID` and `BOKHYLLE_GID` in `.env` to match.

The example selects `v0.6.0`. Existing installations using `latest` can keep that tag. [Back up config and library before upgrading](docs/operations.md#updating-to-060). To pull the image and start the app, run these commands.

```sh
docker compose -f compose.yaml -f compose.image.yaml pull bokhylle
docker compose -f compose.yaml -f compose.image.yaml up -d --no-build bokhylle
```

Open [localhost:8080](http://localhost:8080) on the host and sign in as the administrator. Put an EPUB, PDF or CBZ in `data/library`. Choose **Scan library** during setup or in **Settings → Library**, then open the book.

The Compose defaults are intended for a trusted local network. For access outside your LAN, use an HTTPS reverse proxy and set `BOKHYLLE_SECURE_COOKIES=true`. See [Getting started](docs/getting-started.md) for volume permissions, integrations, and network setup, and [Operations](docs/operations.md) for backups, restores, and updates. Administrators can use **Settings → Server** to check build and storage health, configure database backups, see available releases, and copy diagnostics. The [documentation index](docs/README.md) links the other guides.

To build from source, use `docker compose up -d --build`. For image updates, follow [the image overlay instructions](docs/operations.md#published-image). Optional Jackett and SABnzbd examples are in [Getting started](docs/getting-started.md#optional-jackett-and-sabnzbd-containers).

## Project status

Bokhylle is a **public beta**. Automated tests cover core library, permission, import, reading, and backup flows. Compatibility with physical readers, external services, browsers beyond Chromium, and more NAS setups still needs hands-on validation. Test a restore with your own config and library before relying on backups. See [current limits](docs/getting-started.md#current-limits).

## Documentation and contributions

The [documentation index](docs/README.md) links setup, reader connections, household profiles, and maintenance guides. Start with [Getting started](docs/getting-started.md) after installation, and [Operations](docs/operations.md) for backups, restores, and updates.

Development requires stable Rust with edition 2024 support, Node.js 24, pnpm 10, and make:

```sh
pnpm -C frontend install --frozen-lockfile
make check
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for development and contribution licensing, [AGENTS.md](AGENTS.md) for architecture and invariants, and the [design principles](docs/design-principles.md) for UI work. The [OpenAPI contract](openapi.json) documents the HTTP API and is also served at `/openapi.json`; [API notes](docs/api.md) cover authentication and generated types. Report vulnerabilities through the [security policy](SECURITY.md).

Bokhylle means *bookshelf* in Norwegian. Its source is licensed under [AGPL-3.0-only](LICENSE), including the network source-availability requirement for modified versions. Contributions use the same license; contributors retain their copyright, with no separate agreement required. Dependencies, fonts, and sample books retain their own terms; see [third-party notices](docs/third-party/README.md) and the [demo rights review](demo/RIGHTS.md).

Copyright © 2026 Bokhylle contributors.
