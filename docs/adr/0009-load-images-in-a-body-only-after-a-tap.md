# 9. Load images in a body only after a tap

Status: accepted (2026-12-27)

## Context

The Markdown `body` of a Question can contain images. An Agent chooses their source and alt text. Agents usually run in a sandbox, but the Question Desk does not: an image loaded without asking could open any local file, contact a network share or tell a server that the user is looking at a round. Until now the desk therefore showed only a card with the alt text and the source (#11).

## Decision

- **One tap, one image.** The card has a **Load image** button. Showing a body still opens no file and no connection. A URL can carry data out, as a link can, so the user has to see it first. The tap covers that source in that Question only; it is not stored, so after a restart every image is a card again and a harmful one cannot keep the app from starting. The Agent is not told.
- **A tap must mean the card under it.** A loaded image moves what is below it, so for half a second after a tap or a change the desk ignores further taps, and it ignores double clicks.
- **The text on the card is what gets loaded.** The button is there only for absolute local paths, `file://` URLs of this machine and `https://` URLs whose host and path can be read off the text. There is none for relative, network and device paths, `..`, user names in URLs, hosts that the URL parser rewrites (`0x7f.1`, letters of other alphabets), and invisible characters. The alt text is drawn without its Markdown style, so it cannot pass for the source.
- **Marks and unusual blanks are escaped, not refused.** They can vanish or look like a space, so the card writes them as `\u{308}`. macOS puts such characters into ordinary file names (decomposed accents, U+202F in screenshot names), and those files should still load.
- **The desk connects to the internet for the first time**, and only this way: with `reqwest` and `rustls`, the certificates the operating system trusts, and the proxy from the environment. It sends the User-Agent `question-desk`, no cookies and no `Referer`, and follows no redirects, because their target is not what the card showed; the card names the target instead.
- **Limits.** Only regular files, 20 MB, 15 seconds for `https`, PNG and JPEG by content, a limit on the decoded size, and textures of at most 2048 px. Each load has a thread of its own, so one that hangs blocks neither the window nor quitting.

## Consequences

- `rustls` brings `aws-lc-rs`, which is built from C: building the app needs a C compiler on every platform.
- Opening a file without waiting on a named pipe, and telling a local path from a network or device path, need platform-specific code, which ADR 0005 otherwise avoids.
- A letter of another alphabet can still pass for a similar one in a path. We accept that: the image is shown to the user only, never to the Agent.
- A folder of this machine can be a network mount, and a link in the file system can lead elsewhere than the card shows, also to a network path. We accept both.
- On Windows and macOS the system may contact other hosts to check a server's certificate (revocation, issuer). That can take longer than the 15 seconds, but does not block the window.
- Images in Option descriptions and previews, SVG, WebP and animations stay out.
