# Theta Guardian Monitor

A desktop dashboard for **your own Theta Guardian Nodes**, running as a Claude Artifact app. It checks each node over SSH from your computer, whether the node runs at home or in the cloud, and shows:

- whether the node is running, its sync state and how far it is behind the chain
- an **estimated time to catch up** while syncing
- Stake, Network Stake, Staker's Balance and **Session Earnings** (TFUEL)
- Guardian Peers, Network Height and local finalized height
- Recent Activity from the node log, plus the full console on demand
- a **multi-node view** with one card per node; expand a card to see its complete activity window

Everything it runs on your servers is read-only. Your settings stay on your computer.

There are two editions with the same interface:

| Edition | For whom | Get it |
|---|---|---|
| **Desktop app** (standalone) | anyone, no Claude account needed | installers on the [Releases page](https://github.com/Arn0Nym/theta-guardian-monitor/releases) |
| **Claude Artifact** | Claude users | publish [`guardian-monitor.html`](guardian-monitor.html) in your own Claude account |

## Desktop app (no Claude needed)

1. Download the installer for your system from the [latest release](https://github.com/Arn0Nym/theta-guardian-monitor/releases): Windows `.msi`/`-setup.exe`, macOS `.dmg` (Apple silicon or Intel), Linux `.AppImage`/`.deb`/`.rpm`.
2. Install and open **Theta Guardian Monitor**. The builds are not code-signed yet: on Windows choose *More info → Run anyway* in SmartScreen; on macOS right-click the app → *Open* (or run `xattr -cr "/Applications/Theta Guardian Monitor.app"` once).
3. Open **Settings**, add your node(s) – or use **Import from file…** – and click **Save and check**.

You need `ssh` (OpenSSH) on your computer – built into Windows 10/11, macOS and Linux – and key-based login to each server. The app starts `ssh` directly, without a shell, and passes the read-only check script over stdin. Its source lives in [`desktop/`](desktop): a [Tauri](https://tauri.app) shell whose UI is generated from `guardian-monitor.html` by `desktop/scripts/build-ui.mjs`, so both editions stay identical.

Build it yourself: install the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), then in `desktop/` run `npm install`, `npx tauri icon app-icon.png` and `npm run build`.

## Claude Artifact edition

### Requirements

- The [Claude desktop app](https://claude.ai/download) (Windows or macOS), signed in to your own account
- `ssh` on your computer, with key-based login to each server (passwords are not supported; the app runs ssh in batch mode)
- On each server: a running Theta Guardian Node with RPC enabled on `127.0.0.1` (default port `16888`), plus `curl`
- Optional on the server: `python3` (for Stake, Network Stake and Staker's Balance) and passwordless `sudo` if your log or tmux session belongs to another user

### Install

Live checks need the app's *full access* permission, and Claude grants that only to artifacts from your own account. So publish your own copy instead of opening someone else's link:

1. Download [`guardian-monitor.html`](guardian-monitor.html).
2. In the Claude desktop app, attach the file and ask Claude:
   *“Publish this file as an Artifact and declare the capability `{"desktop": {}}`.”*
3. Open the published artifact and click **Install as app**.
4. In the app, open **Settings**, add your node(s) and click **Save and check**. On the first check the app asks once for full access so it can run `ssh`.

## Settings

Per node you set:

| Field | Example | Notes |
|---|---|---|
| Display name | `GN Frankfurt` | shown on the cards |
| Target | `ubuntu@203.0.113.10` | `user@host` or an alias from your SSH config |
| Port | `22` | |
| Private key file | `~/.ssh/id_ed25519` | leave empty if ssh-agent or your SSH config supplies it |
| Jump host | `admin@bastion.example.com:22` | optional, for nodes behind a bastion |
| Runs as | systemd / Docker / plain process | |
| Service / container name | `theta-guardian` | for a plain process: a `pgrep` pattern |
| RPC port | `16888` | on the server |
| Data directory | `/home/ubuntu/guardian_mainnet` | for disk usage |
| Log source | journalctl / tmux / docker logs / none | tmux also needs session name, optionally user and `TMUX_TMPDIR` |

**Settings → Show the command this computer runs** displays the exact ssh call and the read-only script that runs on the server.

### Import and export

**Settings → Export or import settings** saves all nodes as JSON or loads them from a file (**Import from file…**). Key files are never included, only their paths. See [`examples/import-template.json`](examples/import-template.json) for a home node (systemd + journalctl) and a cloud node (Docker).

## Good to know

- *Behind chain* is measured from the **latest finalized block**. The current height keeps following the network even while a node is stuck, so it says nothing about progress.
- *Session Earnings* sums every increase of the staker wallet's TFUEL balance since the app started. Withdrawals are ignored, but incoming transfers would count.
- The monitor never asks for or stores your Guardian Node key password. If your node prompts for it on start, enter it yourself in the node's console.
- Without the desktop app you can still paste a `theta.GetStatus` response to evaluate sync state.

## Buy me a coffee

Find this monitor useful? A small tip in TFUEL or TDROP keeps it maintained. Send on Theta Mainnet only:

`0x7f8bfe86d8ab93aaebef4d6bdde42019107b0ccf`

## License

[MIT](LICENSE) – free to use, modify and share.

---

Not affiliated with or endorsed by Theta Labs.
