# Troubleshooting

**Windows says it protected my PC.** Releases are not code-signed. Check the file against `SHA256SUMS.txt`, then choose *More info*, *Run anyway*.

```powershell
Get-FileHash .\NEXUS-Setup-x64-1.6.0.msi -Algorithm SHA256
```

**NEXUS does not start, or the window stays empty.** Install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Windows 11 includes it. If the window shows display faults, turn off *Settings, Appearance, Use the graphics card for drawing* and restart.

**NEXUS does not answer, or says it has no AI model.** Press *Set it up* in the line at the top. The window offers a free online key and a private model, and does the rest. You find it again under the state at the top right.

**The key is not accepted.** Copy it again completely, without spaces. New keys of Google can take a minute until they work. Keys of services NEXUS does not recognise can be added in *Settings, AI Providers*.

**The AI engine on this computer could not start.** Usually memory. Close other programs or choose a smaller model in *Settings, Local Models*.

**Ollama was started but did not become ready.** Another program may use port 11434, or Ollama needs an update. Start Ollama from the Start menu and select *Search again*.

**The local model stopped before finishing.** Usually memory. Choose a smaller model, lower *Context length*, or close other programs.

**Replies are slow.** Small models answer faster. The first reply after a pause includes loading the model: raise *Keep model in memory*.

**The model cannot open applications or read files.** Not every model can use actions. Look for "tools" beside its name. Files also need an authorised folder in *Settings, Privacy and Security*.

**A calendar shows "Not reached".** Its address has changed, or the calendar is no longer shared. The events stay. Remove it and add the new address.

**A plugin needs Node.js or uv.** These programs run many MCP servers. Install [Node.js](https://nodejs.org) or [uv](https://docs.astral.sh/uv/), then press *Connect again* in the details of the plugin.

**A translation is wrong or missing.** *Settings, General, Correct texts* changes it at once. *Improve with my AI model* translates all of them anew.

**Temperature shows "Not available".** Many computers offer no temperature reading to normal applications. NEXUS does not estimate one.

**NEXUS does not hear me, or writes words I did not say.** *Settings, Voice, Try the microphone* shows whether a voice arrives. The bar turns green when NEXUS takes the sound for a voice. A television or people in the same room are voices as well.

**The microphone does not work.** Check *Windows Settings, Privacy and security, Microphone*, including *Let desktop apps access your microphone*. Choose an online engine or download the offline one in *Settings, Voice*.

**Alt+N or Ctrl+Alt+Space does nothing.** Another application may own the combination. Change it in *Settings, Keyboard Shortcuts*. If it works only while NEXUS is open, turn on *Also when NEXUS is closed* there.

**A voice of Windows speaks although there is internet.** The natural voices need Microsoft Edge. NEXUS tells once why it changed, and the log in the data folder has a line that begins with `natural voice` or `online voice`. *Settings, Voice, Listen* tries it again. Local-only mode and the choice *Windows (offline)* turn online voices off.

**A text is not read at all.** No voice on this computer speaks its language, and there is no internet. NEXUS leaves it silent instead of reading it with a wrong voice.

**A card or the sidebar is in the wrong place.** Alt+Shift+R puts everything back, and so does *Settings, Cards, Arrangement*.

**Everything is too large or too small.** Ctrl+0 returns to the normal size.

**Reminders do not appear.** NEXUS has to be running. Turn on *Keep running when the window is closed*.

**A damaged database was set aside.** NEXUS started a new one and kept the old file next to it with `.corrupt` in its name. Restore a backup in *Settings, Privacy and Security*.

**Log file.** `%LOCALAPPDATA%\com.emmynshuti.nexus.commandcenter\nexus.log`. It holds error codes, not messages.
