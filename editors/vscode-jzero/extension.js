const path = require("path");
const vscode = require("vscode");
const { LanguageClient, TransportKind } = require("vscode-languageclient/node");

/** @type {LanguageClient | undefined} */
let client;

function workspaceHasJZero(root) {
  try {
    const cargo = path.join(root, "Cargo.toml");
    const fs = require("fs");
    if (!fs.existsSync(cargo)) return false;
    const text = fs.readFileSync(cargo, "utf8");
    return text.includes("jzero-aot-cli") || text.includes("jzero-cli");
  } catch {
    return false;
  }
}

/**
 * @param {vscode.ExtensionContext} context
 */
function activate(context) {
  const config = vscode.workspace.getConfiguration("jzero.lsp");
  if (!config.get("enabled", true)) {
    return;
  }
  const root = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  if (!root || !workspaceHasJZero(root)) {
    return;
  }

  const lspPath = config.get("path", "jzero-aot-lsp");
  const releaseBin = path.join(root, "target", "release", process.platform === "win32" ? "jzero-aot-lsp.exe" : "jzero-aot-lsp");
  const debugArgs = ["run", "-p", "jzero-aot-lsp", "--"];
  const command = require("fs").existsSync(releaseBin) ? releaseBin : lspPath;

  const serverOptions = {
    run: { command, transport: TransportKind.stdio },
    debug: {
      command: "cargo",
      args: debugArgs,
      options: { cwd: root },
      transport: TransportKind.stdio,
    },
  };

  const clientOptions = {
    documentSelector: [{ scheme: "file", language: "java" }],
    synchronize: {
      fileEvents: vscode.workspace.createFileSystemWatcher("**/*.java"),
    },
  };

  client = new LanguageClient("jzero", "JZero", serverOptions, clientOptions);
  context.subscriptions.push(client.start());
}

function deactivate() {
  if (client) {
    return client.stop();
  }
}

module.exports = { activate, deactivate };