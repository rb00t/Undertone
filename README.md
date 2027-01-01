<div align="center">

<img src="docs/images/icon.png" width="112" alt="">

# Undertone

**Your whole Mac, in your wallpaper's colors.**

Undertone makes color palettes from your wallpaper. Pick one, and your folders, accent color, terminal, code editor and browser all change to match.

<a href="https://github.com/rb00t/Undertone/releases/latest/download/Undertone.dmg"><img src="docs/images/download.svg" width="250" alt="Download for Mac"></a>

<sub>Free and open source. Needs a Mac with Apple silicon and macOS 14 or later.</sub>

<img src="docs/images/hero.webp" alt="The Undertone window on a dusk wallpaper. Folders and a terminal are previewed in matching pink, with five palettes below and a switch for each app on the right.">

</div>

## One wallpaper, five palettes

Every wallpaper gives you five to choose from, each in light and dark. The preview shows your folders and terminal in the new colors before anything changes.

<img src="docs/images/palettes.webp" alt="The same folders and terminal in five palettes: Faithful is true to the picture, Muted is soft and calm, Vivid is bright and strong, Mono uses shades of one color, and Contrast is easiest to read.">

## Change the wallpaper, change the mood

<img src="docs/images/wallpapers.webp" alt="Three Undertone windows: warm orange from a coast, green from a forest, and blue from a night sky.">

- **Works with the apps you have.** It supports 30, and each has its own switch.
- **Easy to undo.** Go back one palette, or put everything back as it was before Undertone.
- **Follows your wallpaper.** If you like, new colors apply whenever the picture changes.
- **Private.** There's no account and no tracking, and Undertone never goes online.

## Install

<img src="docs/images/install.webp" alt="Three steps: drag Undertone to Applications, open it once and click Done, then click Open Anyway in System Settings.">

1. **[Download Undertone.dmg](https://github.com/rb00t/Undertone/releases/latest/download/Undertone.dmg)**, open it, and drag **Undertone** onto the **Applications** folder.
2. Open Undertone from Applications. macOS says it can't check the app, because Undertone isn't registered with Apple. Click **Done**.
3. Go to **System Settings → Privacy & Security**, scroll down to **Security**, and click **Open Anyway**.

You only do this once. Open Anyway disappears about an hour after you try to open the app. If it's gone, open Undertone again.

## Use it

1. **Pick a palette** from the five cards at the bottom.
2. **Choose what changes** with the switches on the right.
3. **Press Apply.** Undo takes you back.

## What it themes

| Where | What changes |
|---|---|
| macOS | Light or dark, accent color, text highlight, folder color |
| Browsers | Google Chrome, Brave, Helium, Vivaldi, Firefox, Zen: tabs, toolbar and menus, not websites |
| Terminals | Ghostty, Terminal, iTerm2, kitty, WezTerm, Alacritty, tmux |
| Terminal tools | Neovim, fzf, bat, btop |
| Code editors | Xcode, VS Code, Cursor (now called Grok Build), VSCodium, Zed, Sublime Text, OpenCode |
| Other apps | Obsidian, Typora, Joplin, OBS, calibre, qBittorrent |

Only the apps you have show up, and each one has its own switch. Chrome, Brave, Helium, Vivaldi, OBS, calibre and qBittorrent overwrite their settings when they quit. If one is open, Undertone asks before it closes it, and opens it again afterwards. Browser tabs come back. Private windows and unsent forms don't.

<details>
<summary><b>Apps that need one step from you, once</b></summary>

- **Chrome and Brave on macOS 27 or later:** macOS protects their folders, so Undertone shows an Allow button. It opens System Settings, where you turn on the browser for Undertone under Files & Folders.
- **A browser with an installed theme:** reset it to the default theme in the browser's settings. An installed theme puts itself back at every start, so Undertone skips those profiles. Undo can't reinstall it.
- **WezTerm, if you have a settings file:** set `color_scheme = 'Undertone'` in it. That file is a program, so Undertone doesn't edit it. Without one, Undertone makes it for you.
- **Alacritty, if your settings file has colors:** remove them, because they win over any theme.
- **OpenCode's desktop app:** choose Undertone in Settings, Appearance. After that it follows every palette.

Firefox, Zen and Typora show new colors after a restart. Obsidian needs one the first time. For fzf, Undertone adds one marked line to `.zshrc`, and new terminal windows use it. After an undo, Firefox and Zen keep one hidden setting switched on. It does nothing by itself.

Chrome, Brave and Helium build their own shades from the palette's accent color, so they match closely but not exactly. Safari has no theme setting. It only follows the macOS accent and light or dark.

macOS has eight accent colors, so Undertone picks the closest. Folder colors can be any color, but only on macOS versions that have that setting.

</details>

<details>
<summary><b>Choosing colors</b></summary>

- **Main color:** when a picture has several clearly different colors, pick the one the palettes are built on.
- **Follow the wallpaper:** applies the palette again whenever the wallpaper changes. It goes on after you close the window, until you quit Undertone. Open at Login, in the Undertone menu, starts it with your Mac without showing the window. It never closes an app by itself, so an open browser waits until you press Apply.

Undertone remembers your palette, look and switches. The Palette menu can switch everything on or off at once.

A tool that quits apps without windows also stops following. Add Undertone to its exceptions.

</details>

## Undo

Undertone saves the old settings before it changes anything.

- **Undo** goes back one palette.
- **Restore Original Setup** in the Undertone menu puts everything back as it was before you first used it.

If you changed a setting yourself in the meantime, Undertone leaves your version alone and tells you.

## Remove Undertone

1. Choose **Restore Original Setup** in the Undertone menu.
2. Quit Undertone and drag it from Applications to the Trash.

<details>
<summary><b>Reading the wallpaper</b></summary>

Undertone reads the picture file your wallpaper comes from. It never records your screen. For Apple's moving wallpapers, and those macOS draws itself, it uses the still picture macOS keeps. Solid colors work too.

Two kinds can't be read, because macOS doesn't say which picture is showing: a folder that shuffles, and moving wallpapers made by other apps. Choose a picture yourself for those.

macOS may ask you to allow this when the picture is in Desktop, Documents or Downloads.

Some wallpaper apps, such as Unsplash, keep the picture in a private folder that macOS protects. Then Undertone asks you to choose it, starting in the right folder. It keeps a copy in its cache folder, so you only do this again when the wallpaper changes. You can also choose any other picture, or drop one on the preview or the Dock icon.

</details>

## Command line

```bash
/Applications/Undertone.app/Contents/MacOS/undertone help
```

`list`, `palettes`, `apply`, `undo` and `restore` do the same as the window.

## Build it yourself

You need a current [Rust](https://rustup.rs) (1.89 or later) and Apple's command line tools (`xcode-select --install`).

```bash
git clone https://github.com/rb00t/Undertone.git
```

```bash
cd Undertone && scripts/package.sh
```

This makes `dist/Undertone.app` and `dist/Undertone.dmg`. To run the tests, use `cargo test --workspace`. They use a pretend Mac, so your own settings stay as they are.

## Add an app

Add a file to `crates/core/src/adapters` and list it in `mod.rs`. An adapter says whether the app is installed and which settings to change. Saving, undoing and error handling come for free. `crates/core/tests` runs every adapter against a pretend Mac.

<details>
<summary><b>How it changes macOS colors</b></summary>

macOS has no public way to set the accent or folder color. Undertone uses private calls in a small separate program, `undertone-colors`, and checks each one first. If a macOS update removes one, that row turns off and everything else keeps working.

[Scene](https://github.com/InsaneArts/Scene) (MIT) showed the way for these calls.

</details>

## Help and ideas

Found a problem or want another app supported? [Open an issue](https://github.com/rb00t/Undertone/issues). Pull requests are welcome too: see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)

<div align="center"><sub>AI tools were used to make this app.</sub></div>
