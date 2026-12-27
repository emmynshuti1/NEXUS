# Security

## Reporting

If the repository's [Security tab](https://github.com/emmynshuti1/NEXUS/security) shows a **Report a vulnerability** button, please use it: the report stays private. If it does not, open an issue that only asks for a private contact, without describing the problem. Only the latest release is supported.

## How NEXUS protects you

| Risk | Protection |
|---|---|
| Stolen API keys | Keys are held only by Windows Credential Manager. The interface sees the last four characters. Keys are removed from provider error texts, and never enter the database, logs, backups or exports. Changing a provider's address deletes its stored key |
| A model doing something harmful | Models choose from a fixed list of 313 actions and the actions of plugins you added. There is no shell access. Arguments are checked against a schema. Acting outside NEXUS needs your click by default. Deleting, emptying the Recycle Bin, shutting down and restarting always do. Harmless changes that are undone in a moment, such as the volume, do not ask. Files are never overwritten, and a renamed file keeps its type |
| A model misusing other programs | Working in another program needs your permission, for one step or for one conversation. Buttons that send, pay, delete, publish or confirm are asked about every time, also when they are chosen by a number or a point on the screen. Command windows, the Run window, the registry, password managers, password fields and NEXUS itself are refused in the core. The Windows key is not available to models. Moving the mouse pauses NEXUS and Esc twice stops it. The list of weighty words covers English and French, so watch what happens in other languages |
| Instructions hidden in documents | File contents are marked as information, cannot approve anything, and cannot change permissions |
| A web page that attacks | Reading a page asks first and shows the address. Addresses on your own network are refused, also after a redirect, and the page is treated as information |
| A harmful plugin | A plugin is a description and brings no code. Its server is fixed: neither a model nor an answer can send a request elsewhere, and addresses in your network are refused unless you entered them. Plugins you added ask before every action, and actions a server calls destructive always do. Keys stay in Windows Credential Manager and do not follow a redirect. MCP servers that are programs run with your rights, so NEXUS shows the exact command and waits for your yes |
| Other programs using the light engine | It listens only on this computer, at a new port, and answers only with a key that is new at every start |
| Files read without consent | Only folders you authorise, files you choose in the file window, and documents NEXUS made itself can be read. Paths are resolved first, so links and `..` cannot escape. Sending file contents to an online provider asks again |
| Malicious Markdown | Raw HTML is not rendered, remote images are not loaded, and only `http` and `https` links open. A content security policy blocks scripts from outside the application |
| Tampered downloads | The light engine and its models, the Ollama installer, the speech engine, speech models, voices and updates are checked against published SHA-256 values. The Ollama installer must also carry a valid signature |
| Eavesdropping | The microphone opens only when you press the button. The core hands out one microphone at a time, takes it back when its window is hidden, and passes on only what its detector takes for a voice. Hands-free listening is off by default, shows a banner, and works only with on-device recognition. A spoken conversation is always visible and ends by itself when nobody speaks. Dictation ends after 20 seconds of silence. Meeting notes are shown on every screen while they run, need your click or your permission to start, and never save the sound |
| Dictated or improved text in the wrong place | Only you start it, with a shortcut. Password fields, command windows and password managers are refused. A version cleaned by a model is used only if it still consists of your words |
| Files in the preview | Only files you attached are opened. They are parsed, never executed, drawn as pictures and text, and scripts or links in them do nothing |

NEXUS runs as a normal user and the installer needs no administrator rights.

## Known limits

- Releases are **not code-signed**, because no signing certificate is available. Windows SmartScreen may warn on first start. Compare the file with `SHA256SUMS.txt`.
- Updates are trusted because they come from this repository over HTTPS and match the hash GitHub publishes. That does not protect against a compromised repository.
- Data on disk is not encrypted beyond what Windows offers. Use BitLocker or device encryption for that.
