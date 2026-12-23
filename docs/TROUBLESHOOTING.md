# Troubleshooting

**Windows says it protected my PC.** Releases are not code-signed. Check the file against `SHA256SUMS.txt`, then choose *More info*, *Run anyway*.

```powershell
Get-FileHash .\NEXUS-Setup-x64-1.0.0.msi -Algorithm SHA256
```

**NEXUS does not start, or the window stays empty.** Install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Windows 11 includes it. If the window shows display faults, turn off *Settings, Appearance, Use the graphics card for drawing* and restart.

**"No AI model is set up yet."** Open *Settings, Local Models* and install one, or add an online provider.

**Ollama was started but did not become ready.** Another program may use port 11434, or Ollama needs an update. Start Ollama from the Start menu and select *Search again*.

**The local model stopped before finishing.** Usually memory. Choose a smaller model, lower *Context length*, or close other programs.

**Replies are slow.** Small models answer faster. The first reply after a pause includes loading the model: raise *Keep model in memory*.

**The model cannot open applications or read files.** Not every model can use actions. Look for "tools" beside its name. Files also need an authorised folder in *Settings, Privacy and Security*.

**Temperature shows "Not available".** Many computers offer no temperature reading to normal applications. NEXUS does not estimate one.

**The microphone does not work.** Check *Windows Settings, Privacy and security, Microphone*, including *Let desktop apps access your microphone*. Download the offline speech engine in *Settings, Voice*.

**Ctrl+Alt+Space does nothing.** Another application may own the combination. Change it in *Settings, Keyboard Shortcuts*.

**Reminders do not appear.** NEXUS has to be running. Turn on *Keep running when the window is closed*.

**A damaged database was set aside.** NEXUS started a new one and kept the old file next to it with `.corrupt` in its name. Restore a backup in *Settings, Privacy and Security*.

**Log file.** `%LOCALAPPDATA%\com.emmynshuti.nexus.commandcenter\nexus.log`. It holds error codes, not messages.
