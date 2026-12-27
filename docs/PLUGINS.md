# Plugins

A plugin gives NEXUS further actions, further commands, or both. You ask in ordinary words, and NEXUS chooses the right action by itself. Everything is in *Settings, Plugins*.

## Three ways to get one

1. **Ready to use.** 59 plugins come with NEXUS and wait until you add them: Wikipedia, recipes, radio, books, science papers, Todoist, Notion, Telegram, Home Assistant, study and writing commands, and more. Most need no account.
2. **From others.** *Find in the directory* searches the open directory of the [Model Context Protocol](https://modelcontextprotocol.io) (MCP), in which thousands of servers for AI programs are listed. *File or address* takes the address of such a server, a plugin file, or the settings of Claude Desktop, VS Code and other programs.
3. **Your own.** *Make your own* connects a web service with a small form. *Save as file* gives it to others, without your keys.

## What a plugin may do

- A plugin is a description. NEXUS carries it out, and a plugin cannot do anything NEXUS has no way for.
- Plugins that come with NEXUS may look things up without asking. They ask before they send or change something.
- Plugins you add yourself ask before **every** action. *Act without asking* changes that for one plugin. Actions that a server calls destructive always ask.
- The name of the server stands in the plugin. The words of a model can fill in a search, but never choose another server. Addresses in your own network are reached only when you have entered them yourself.
- Keys are kept in Windows Credential Manager. They are not in the database, a backup, an export or a saved plugin.
- Local-only mode stops every plugin that uses the internet.

**Programs.** Some MCP servers are programs that run on your computer. They can do everything you can do, so NEXUS shows the exact command and starts nothing before you agree. Such servers usually need [Node.js](https://nodejs.org) or [uv](https://docs.astral.sh/uv/). They end together with NEXUS.

Servers that ask you to sign in through a web page (OAuth) are not supported yet. Servers that accept a key or a token are.

## Format of a plugin file

A JSON file with this content:

```json
{
  "id": "buses",
  "name": "Bus times",
  "description": "Next buses at a stop.",
  "options": [
    { "id": "key", "label": "API key", "secret": true, "help": "From example.com/account" }
  ],
  "actions": [
    {
      "name": "next",
      "title": "Next buses",
      "description": "Next buses at a stop. Use it for questions about buses.",
      "words": "bus stop departure timetable",
      "parameters": { "stop": { "type": "string", "description": "Name of the stop" } },
      "required": ["stop"],
      "request": {
        "method": "GET",
        "url": "https://api.example.com/stops",
        "query": { "name": "{stop}" },
        "headers": { "X-Api-Key": "{option.key}" }
      },
      "result": { "path": "data/departures", "fields": ["line", "to=destination/name", "minutes"], "limit": 8 }
    }
  ],
  "commands": [
    { "key": "commute", "title": "Plan my way to work", "prompt": "Find the next buses for my way to work from: " }
  ]
}
```

| Part | Meaning |
|---|---|
| `options` | What the user fills in. `secret` ones are stored like passwords, `optional` ones may stay empty |
| `parameters`, `required` | What the model fills in, as JSON Schema |
| `request` | `{name}` is a parameter, `{option.name}` an option. An empty value is left out. `body` is sent as JSON |
| `open` | Instead of `request`: an address that opens in the browser |
| `writes` | `true` if the action sends or changes something. It then asks first |
| `result` | Which part of the answer the model reads. `label=path/to/value` renames a field |
| `commands` | Texts that appear in the message field after typing `/` and the key |
| `server` | An MCP server instead of actions: `{ "url": "https://…" }`, or `{ "command": "npx", "args": ["-y", "package"], "env": {} }` |
