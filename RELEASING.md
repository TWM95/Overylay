# Sharing Overylay with friends

This guide covers three things:

1. [One-time setup](#1-one-time-setup-about-10-minutes) (you do this once)
2. [Making a release](#2-making-a-release) (every time you want to share new features)
3. [What your friends do](#3-what-your-friends-do) (send them this part)

GitHub builds the installer for you on its own Windows machines, so your friends never need Node, Rust or any build tools. You never need to build the installer on your PC either.

## 1. One-time setup (about 10 minutes)

Updates are protected by a **signing key**. It's two matching pieces of text:

- A **private key** (secret). GitHub uses it to stamp each installer. Never share it or put it in the code.
- A **public key**. It's built into the app, so the app only accepts updates stamped with your private key. Even if someone tampered with a download, your friends' copies would refuse it.

### 1a. Make the key

Open **Terminal**, go to the project, and make sure you have the latest code:

```powershell
cd $HOME\Documents\Overylay
git pull
npm install
```

Then make the key:

```powershell
npm run tauri signer generate -- -w "$HOME\.tauri\overylay.key"
```

It asks for a password twice. Pick one and **write it down somewhere safe** (a password manager is ideal). Nothing shows on screen while you type, that's normal.

**Success:** it prints `Your keypair was generated successfully` and creates two files in `C:\Users\tm\.tauri\`: `overylay.key` (private) and `overylay.key.pub` (public).

> Keep a backup of `overylay.key` and the password, for example on a USB stick or in your password manager. If you lose either one, the copies your friends already have can't auto-update any more, and they'd have to reinstall by hand once.

### 1b. Give the keys to GitHub

Open your repo's settings page: [github.com/TWM95/Overylay/settings/secrets/actions](https://github.com/TWM95/Overylay/settings/secrets/actions).

**Secret 1: the private key.** In Terminal, run this. It copies the private key to your clipboard without showing it:

```powershell
Get-Content "$HOME\.tauri\overylay.key" | Set-Clipboard
```

On the GitHub page, on the **Secrets** tab, click **New repository secret**.
- Name: `TAURI_SIGNING_PRIVATE_KEY`
- Secret: press **Ctrl+V** to paste
- Click **Add secret**

**Secret 2: the password.** Click **New repository secret** again.
- Name: `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
- Secret: the password you picked in step 1a
- Click **Add secret**

**Variable: the public key.** In Terminal, run:

```powershell
Get-Content "$HOME\.tauri\overylay.key.pub" | Set-Clipboard
```

On the same GitHub page, switch to the **Variables** tab and click **New repository variable**.
- Name: `TAURI_UPDATER_PUBKEY`
- Value: press **Ctrl+V** to paste
- Click **Add variable**

**Success:** the Secrets tab lists two secrets and the Variables tab lists one variable. You're done with setup.

## 2. Making a release

Do this whenever you've merged new features into `main` and want your friends to get them.

1. Open [github.com/TWM95/Overylay/actions/workflows/release.yml](https://github.com/TWM95/Overylay/actions/workflows/release.yml).
2. Click **Run workflow** on the right.
3. Leave **Use workflow from** on `main`.
4. **New version number:** type a number higher than the last release. Use three numbers with dots:
   - First ever release: `0.1.0`
   - Small fixes: bump the last number (`0.1.0` → `0.1.1`)
   - New features: bump the middle number and reset the last (`0.1.1` → `0.2.0`)
5. **What's new:** one short sentence, like `Added the TFT item cheat sheet.` Your friends see this in the update banner.
6. Click the green **Run workflow** button.

It takes about 15 to 25 minutes (GitHub builds everything from scratch). You can watch it on the Actions page: a yellow dot means running, a green tick means done.

**Success:** a new release appears at [github.com/TWM95/Overylay/releases](https://github.com/TWM95/Overylay/releases) with a file named like `Overylay_0.2.0_x64-setup.exe`. Friends who already have the app will see the update the next time they open it.

**If it fails** (red cross), click into the run. The first step, **Check setup and version**, explains the common problems in plain words: a missing secret or variable, or a version number that was already used. Fix it and run the workflow again.

## 3. What your friends do

Send your friends this link, which always points to the newest version:

**[github.com/TWM95/Overylay/releases/latest](https://github.com/TWM95/Overylay/releases/latest)**

### Installing (first time only)

1. On that page, under **Assets**, click the file ending in **`x64-setup.exe`** to download it.
2. **If the browser warns** that the file "isn't commonly downloaded": in Edge, hover over the download, click **⋯**, then **Keep**, then **Show more**, then **Keep anyway**. In Chrome, click **Keep**.
3. Double-click the downloaded file.
4. **Windows shows a blue box: "Windows protected your PC".** Click **More info**, then **Run anyway**. (Why this happens is explained [below](#about-the-windows-protected-your-pc-warning).)
5. The installer opens. Click **Next** / **Install** and then **Finish**. It installs just for that Windows user, so it doesn't need an admin password.
6. Open **Overylay** from the Start menu.

Tip for League: run the game in **Borderless** or **Windowed** mode, otherwise the overlay can't show on top. The overlay toggle is **Ctrl+Shift+O**.

### Getting updates

Nothing to download again. When a new version is out, a blue banner appears at the top of Overylay when they open it:

> **Overylay 0.2.0 is ready.** Added the TFT item cheat sheet. **[Update and restart]** [Later]

Clicking **Update and restart** downloads the update, shows a small progress window for a few seconds, and reopens Overylay on the new version. No SmartScreen warning appears for updates. **Later** hides the banner until the next time they open the app.

## About the "Windows protected your PC" warning

Windows shows this for any program that isn't **code signed**, meaning stamped with a paid certificate that proves who published it. It's not a virus warning. It means Windows doesn't know who "Overylay" is yet. The installer is built by GitHub straight from the code in this repo.

It only appears on the first install. Updates don't trigger it.

To get rid of it you'd need a code signing certificate. None of these are needed for 3 to 5 friends, but if you ever want it gone:

| Option | Cost | Catch |
| --- | --- | --- |
| Keep it unsigned | Free | Friends click **More info → Run anyway** once. |
| [Azure Artifact Signing](https://azure.microsoft.com/en-us/pricing/details/artifact-signing/) (was "Trusted Signing") | About $10 a month | Microsoft checks your ID first, and individual sign-up has been limited to some countries (it was US and Canada). Easiest to hook into this release workflow. |
| [SignPath Foundation](https://signpath.org/) | Free | Only for open source projects. The repo would need an open source license, and they review the project before approving. |
| Classic certificate from a certificate seller | Roughly $200 to $400 a year | Needs ID checks and usually a hardware key. Overkill here. |

Signing the installer is separate from the update key in step 1. The update key is free and already protects your friends' updates.
