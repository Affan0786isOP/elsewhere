# Builds, releases and updates

## Making a release

1. Raise `version` in `shell/sonari-bin/Cargo.toml` (three numbers), run `cargo update -p sonari-bin` for the lock file.
2. Open a pull request. Actions tests it and opens the browser; look at the screenshots in the `elsewhere` artifact.
3. Merge to `main`. When that version has no release yet, `.github/workflows/elsewhere.yml` builds it, opens it once more, packages it and publishes `v<version>`. Then it starts the release before, and sees it update itself to the new one.

A push to `main` with the same version makes nothing. Without a new version, changes reach nobody.

| File of a release | For |
| --- | --- |
| `Elsewhere-Setup.exe` | installing, without administrator rights |
| `elsewhere.exe` | the program alone; what updates bring |
| `elsewhere-update.json` | version, size and SHA-256 of it; Elsewhere reads this |
| `SHA256SUMS.txt` | checking by hand |

By hand on Windows: `.\scripts\package.ps1` (needs NSIS 3) makes the same in `dist\`.

## How Elsewhere updates itself

`update.rs` asks `api.github.com/repos/Affan0786isOP/elsewhere/releases/latest` 20 seconds after the start and once a day, or when **Check Now** is pressed in Settings → About. A newer version is written beside the program as `elsewhere.exe.new`, compared with what the release says, and started once with `--check`. When Elsewhere closes or is restarted, the running file is renamed to `.old` and the new one takes its name. Tabs come back.

### The token

It is asked for only when GitHub shows no release without one that works: `prefs::About::needs_token`. While updates come, Settings has no row for it.

A private repository shows its releases only to its owner. Elsewhere → Settings → About → **Open GitHub** shows the page for a new token with all but the repository filled in. By hand: GitHub → Settings → Developer settings → Personal access tokens → Fine-grained tokens → Generate new token:

- Repository access: *Only select repositories* → `elsewhere`
- Permissions: *Contents* → **Read-only**. Nothing else.
- Expiration: as long as you like. When it ends, updates stop and Settings says so.

Copy it, then Elsewhere → Settings → About → GitHub access token → **Paste**. It is encrypted by the Windows account (`github-token.dat`), sent to `api.github.com` alone, and not passed on to the server GitHub redirects downloads to. Public repositories need none.

**Never put a token in the code, a commit or a chat.** If one gets out, revoke it on GitHub.

### Signing

Releases are not signed. What protects them is HTTPS, the token and the SHA-256; whoever can publish in this repository can update the browser. A signature would only help with a key kept off GitHub, and then releases could not be made by Actions. The code for it is there: with a public key in `update-key.txt` (`scripts/update-key.ps1` makes a pair), Elsewhere takes only signed releases and `package.ps1` signs with `ELSEWHERE_UPDATE_KEY`.

## Actions minutes

A private repository on a free plan has 2,000 minutes a month, and Windows counts double. A pull request push takes about 20 to 25 Windows minutes (counted 40 to 50), a release about 20. That is some 40 runs a month. Docs alone run nothing. Public repositories pay nothing.

## When it goes wrong

- *No release to see*: no token, an expired one, or one without this repository. Paste another.
- *The update was refused*: the download was not what the release says. Try again; if it stays, the release's files were changed after it was made: make a new version.
- A release that is broken: make a higher version. Elsewhere never goes back to a lower one. To go back by hand, install an older `Elsewhere-Setup.exe` and turn off automatic updates.
- The release job failed halfway: it leaves a draft. Delete the draft on GitHub and run the job again.
