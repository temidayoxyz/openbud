<p align="center"><img src="web/public/openbud.webp" width="80" alt=""></p>

<h1 align="center">OpenBud</h1>

<p align="center">A personal AI assistant that remembers what you choose to share and runs routines on your computer.</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#create-your-first-bud">First launch</a> ·
  <a href="#run-from-source">Run from source</a> ·
  <a href="DESIGN.md">Design system</a>
</p>

![OpenBud welcome screen with Miso and the Welcome, Connect and Create steps](docs/images/welcome.png)

OpenBud uses [OpenCode](https://opencode.ai/docs/) to run models and tools. Each **Bud** has its own instructions, workspace, conversation and private memory. You can share notes across Buds, schedule work and review what happened after you close the chat.

## Download

| Platform | OpenBud 2.0.0 |
| --- | --- |
| Windows 10 or 11 · x64 | [Setup EXE][exe] · [MSI][msi] |
| macOS | [Apple silicon DMG][arm] · [Intel DMG][intel] |
| Linux · x64 | [AppImage][appimage] · [Debian / Ubuntu DEB][deb] · [Fedora RPM][rpm] |

[Release notes and installation steps](https://github.com/temidayoxyz/openbud/releases/tag/v2.0.0) · [SHA-256 checksums][checksums] · [All releases](https://github.com/temidayoxyz/openbud/releases)

The installers are unsigned. The Mac builds are also unnotarized. Your operating system may warn you or block installation. Verify your download against the published checksums.

**Upgrading?** Quit OpenBud and back up your [data directory](docs/operations.md#data-locations) first. Existing profiles, including older demo Buds, are preserved. Review schedules before upgrading because overdue routines can run on startup.

## Create your first Bud

A fresh installation starts empty. The characters on the welcome screen are illustrations.

1. **Connect OpenCode.** Choose **Continue** and install OpenCode 1.19.6 or use your own CLI. Choose a model or keep the configured default. If your provider needs a login, run [`opencode auth login`](docs/operations.md#opencode-installation) with the CLI OpenBud uses. A listed model can still require credentials.
2. **Choose an identity.** Select **Set up my Bud** or **Continue offline**. Pick a portrait and color, give your Bud a name and role, then review its workspace and instructions.
3. **Create the Bud.** Leave the first task blank to open an empty conversation. **Create Bud and start task** sends the task immediately. Sending requires a working OpenCode connection and model.

To try a daily routine, open your Bud’s details, choose **Add routine** under **Routines** and select **Daily at a time**. Set the time and time zone. Try *“Review my active goals and suggest one next step for each.”* Look in **Tasks** for the result and **Runs** for execution details.

## Working with a Bud

| To… | Go to… |
| --- | --- |
| Find a message or export a conversation | **Chat → History** with Ctrl+K or ⌘K. Export includes the whole loaded chat, even during a search. |
| Review shared and private notes | **Memory**. Open **Memory, alerts & files** to opt into preference learning, follow-ups, notifications or file previews. |
| Answer a question or approve a tool | **Chat** or **Tasks**. **Allow once** grants one request. Declining or waiting ten minutes stops the turn. |
| Check a failure or interrupted task | **Runs**. Review possible side effects before starting a follow-up. OpenBud automatically resumes only queued requests known to be unsent after a restart. |
| Inspect MCP services or pause automation | **Settings**. Pausing prevents new autonomous work. In-progress work can finish. |

**Keep OpenBud running.** Closing the desktop window leaves it in the tray. In web mode you can close the tab while the server runs. Quitting the app or putting the computer to sleep suspends scheduling. Overdue routines run once when scheduling resumes.

**Know what leaves your computer.** OpenBud stores profiles, messages and memory locally. Your model provider receives prompts and relevant context, including text you attach. Provider charges may apply. OpenCode controls tool access. Choosing a workspace sets the starting directory. Tools may have access beyond it. Use a trusted folder and review tool permissions before enabling routines.

## Run from source

From the repository root, use stable Rust 1.89 or later, Node.js 24 and pnpm 10.

```sh
pnpm --dir web install --frozen-lockfile
pnpm --dir web build
cargo run --locked -p openbud-server
```

Open [127.0.0.1:4098](http://127.0.0.1:4098). The server embeds the web build and uses the current directory as its default workspace. Keep the port private and run only one process per data directory.

## Documentation

- [Operations](docs/operations.md) covers desktop builds, configuration, permissions, data locations, recovery and tests.
- [Architecture](ARCHITECTURE.md) traces a request from the interface to OpenCode and back.
- [Design system](DESIGN.md) and [artwork guide](art/README.md) cover the interface and mascot family.
- [Audit](AUDIT.md), [implementation and QA](IMPLEMENTATION.md) and [changelog](CHANGELOG.md) track engineering decisions and releases.

[MIT license](LICENSE)

[exe]: https://github.com/temidayoxyz/openbud/releases/download/v2.0.0/OpenBud_2.0.0_x64-setup.exe
[msi]: https://github.com/temidayoxyz/openbud/releases/download/v2.0.0/OpenBud_2.0.0_x64.msi
[arm]: https://github.com/temidayoxyz/openbud/releases/download/v2.0.0/OpenBud_2.0.0_aarch64.dmg
[intel]: https://github.com/temidayoxyz/openbud/releases/download/v2.0.0/OpenBud_2.0.0_x64.dmg
[appimage]: https://github.com/temidayoxyz/openbud/releases/download/v2.0.0/OpenBud_2.0.0_amd64.AppImage
[deb]: https://github.com/temidayoxyz/openbud/releases/download/v2.0.0/OpenBud_2.0.0_amd64.deb
[rpm]: https://github.com/temidayoxyz/openbud/releases/download/v2.0.0/OpenBud_2.0.0_amd64.rpm
[checksums]: https://github.com/temidayoxyz/openbud/releases/download/v2.0.0/SHA256SUMS.txt
