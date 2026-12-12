# Install

Agent Control Centre comes as two programs:

- `agent-control-centre`: the window (people call it the HUD).
- `acc`: a small command-line tool that agents and scripts use to talk to the window.

## Linux

**Debian or Ubuntu.** Download `agent-control-centre_<version>_amd64.deb` from the
[Releases page](https://github.com/muzammil5539/agent-control-centre/releases) and install it:

```sh
sudo apt install ./agent-control-centre_<version>_amd64.deb
```

That puts both programs on your path. Start it from your app menu or by typing `agent-control-centre`.

**Any other distribution.** Download `agent-control-centre-<version>-linux-x86_64.tar.gz`, unpack it and
copy both programs somewhere on your path:

```sh
tar -xzf agent-control-centre-<version>-linux-x86_64.tar.gz
cd agent-control-centre-<version>-linux-x86_64
mkdir -p ~/.local/bin && cp agent-control-centre acc ~/.local/bin/
agent-control-centre
```

For the tray icon you need a desktop with a system tray. KDE, Cinnamon and XFCE have one. On GNOME,
install the AppIndicator extension first. Without a tray the app still works, but closing the window quits it.

## Windows

1. Download `agent-control-centre-<version>-windows-x86_64.zip` and unzip it, for example to
   `C:\Program Files\Agent Control Centre`.
2. Double-click `agent-control-centre.exe`.
3. Windows shows a SmartScreen warning the first time, because the app isn't code-signed yet. Click
   **More info**, then **Run anyway**.
4. To use `acc` from any terminal, add that folder to your `PATH`: Start menu, search "environment
   variables", **Edit the system environment variables**, **Environment Variables**, select `Path`,
   **Edit**, **New**, paste the folder, OK.

On Windows, Stop works for agents but Pause and Resume don't yet.

## Check the download (optional)

Each release has a `SHA256SUMS.txt`. Compare it with:

```sh
sha256sum agent-control-centre-*            # Linux
Get-FileHash agent-control-centre-*.zip      # Windows PowerShell
```

## Build it yourself

You need Rust (stable). From the source folder:

```sh
cargo build --release        # programs in target/release
cargo run --release          # opens the window
cargo run --release --bin acc -- status
```

A build from source is the community edition, with every Pro feature switched on. The ready-made
release builds are what Pro licence keys are for. See [Pro and your licence](pro-licence.md).

## Update or remove

- **Update:** install the new release over the old one. Your settings and history stay, because they
  live in your data folder, not next to the program.
- **Remove:** `sudo apt remove agent-control-centre`, or delete the files you copied. To remove your
  settings and history too, delete the data folder:
  `~/.local/share/agent-control-centre/` on Linux, `%APPDATA%\agent-control-centre\` on Windows.
  If you installed the Claude Code hooks, run `acc install-hooks --uninstall` first.

Next: [First run and the layout](first-run.md).
