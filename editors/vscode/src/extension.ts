import * as vscode from "vscode";
import {
	LanguageClient,
	type LanguageClientOptions,
	RevealOutputChannelOn,
	type ServerOptions,
	State,
} from "vscode-languageclient/node";

import { probe } from "./binary";
import { Serial } from "./serial";
import { CommentStatus, type ServerState } from "./status";

const SECTION = "ocomment";
const QUICK_START = "https://github.com/34dipity/OComment#quick-start";

class OComment {
	private readonly output: vscode.LogOutputChannel;
	private readonly item: vscode.StatusBarItem;
	private readonly status: CommentStatus;
	private readonly watcher: vscode.FileSystemWatcher;
	private readonly disposables: vscode.Disposable[] = [];
	private readonly lifecycle = new Serial();
	private client: LanguageClient | undefined;
	private clientState: vscode.Disposable | undefined;
	private state: ServerState = "stopped";

	constructor(context: vscode.ExtensionContext) {
		this.output = vscode.window.createOutputChannel("OComment", {
			log: true,
		});
		this.item = vscode.window.createStatusBarItem(
			vscode.StatusBarAlignment.Right,
			0,
		);
		this.status = new CommentStatus(this.item);
		this.watcher = vscode.workspace.createFileSystemWatcher(
			"**/.ocomment.{toml,lock}",
		);
		this.disposables.push(this.output, this.item, this.watcher);

		this.register("ocomment.fixActiveDocument", () => this.fixActiveDocument());
		this.register("ocomment.restartServer", () => this.restart());
		this.register("ocomment.showOutput", () => {
			this.output.show(true);
		});

		this.disposables.push(
			vscode.languages.onDidChangeDiagnostics(() => {
				this.refresh();
			}),
			vscode.workspace.onDidChangeConfiguration((event) => {
				if (event.affectsConfiguration(SECTION)) {
					void this.restart();
				}
			}),
		);
		context.subscriptions.push(...this.disposables);
	}

	private register(name: string, handler: () => unknown): void {
		this.disposables.push(
			vscode.commands.registerCommand(name, () => handler()),
		);
	}

	private configuration(): vscode.WorkspaceConfiguration {
		return vscode.workspace.getConfiguration(SECTION);
	}

	private workspaceRoot(): string | undefined {
		const folder = vscode.workspace.workspaceFolders?.[0];
		return folder?.uri.scheme === "file" ? folder.uri.fsPath : undefined;
	}

	private refresh(): void {
		this.status.update(this.state, vscode.languages.getDiagnostics());
	}

	private enter(state: ServerState): void {
		this.state = state;
		this.refresh();
	}

	async start(): Promise<void> {
		return this.lifecycle.run(async () => {
			await this.shutdown();
			await this.launch();
		});
	}

	private async launch(): Promise<void> {
		const configuration = this.configuration();
		if (!configuration.get<boolean>("enable", true)) {
			this.output.info("ocomment.enable is off; the server is stopped.");
			this.enter("disabled");
			return;
		}

		const workspaceRoot = this.workspaceRoot();
		const report = await probe({
			configured: configuration.get<string>("path", ""),
			workspaceRoot,
		});
		if (report.error !== undefined || report.located === undefined) {
			this.output.error(`Cannot start OComment: ${String(report.error)}`);
			this.enter("unavailable");
			this.announceMissing(String(report.error));
			return;
		}
		this.output.info(`Using ${report.located} (${String(report.version)})`);

		const serverOptions: ServerOptions = {
			command: report.located,
			args: ["lsp", ...configuration.get<string[]>("extraArgs", [])],
			options: workspaceRoot === undefined ? {} : { cwd: workspaceRoot },
		};
		const languages = configuration.get<string[]>("languages", []);
		const clientOptions: LanguageClientOptions = {
			documentSelector: languages.map((language) => ({
				scheme: "file",
				language,
			})),
			synchronize: {
				fileEvents: this.watcher,
			},
			diagnosticPullOptions: { onChange: true, onSave: true },
			outputChannel: this.output,
			revealOutputChannelOn: RevealOutputChannelOn.Never,
		};

		const client = new LanguageClient(
			"ocomment",
			"OComment",
			serverOptions,
			clientOptions,
		);
		this.client = client;
		this.clientState = client.onDidChangeState((event) => {
			this.enter(event.newState === State.Running ? "running" : "stopped");
		});
		this.enter("starting");
		try {
			await client.start();
			this.enter("running");
		} catch (error) {
			this.output.error(`OComment failed to start: ${String(error)}`);
			this.client = undefined;
			this.enter("stopped");
		}
	}

	async stop(): Promise<void> {
		return this.lifecycle.run(() => this.shutdown());
	}

	private async shutdown(): Promise<void> {
		const client = this.client;
		this.client = undefined;
		this.clientState?.dispose();
		this.clientState = undefined;
		if (client !== undefined) {
			await client.stop().catch((error: unknown) => {
				this.output.error(`OComment did not stop cleanly: ${String(error)}`);
			});
		}
		this.enter("stopped");
	}

	async restart(): Promise<void> {
		await this.start();
	}

	private announceMissing(reason: string): void {
		const install = "Install OComment";
		const settings = "Open settings";
		void vscode.window
			.showWarningMessage(`OComment: ${reason}`, install, settings)
			.then(async (choice) => {
				if (choice === install) {
					await vscode.env.openExternal(vscode.Uri.parse(QUICK_START));
				} else if (choice === settings) {
					await vscode.commands.executeCommand(
						"workbench.action.openSettings",
						"ocomment.path",
					);
				}
			});
	}

	private async fixActiveDocument(): Promise<void> {
		const editor = vscode.window.activeTextEditor;
		if (editor === undefined) {
			void vscode.window.showWarningMessage(
				"OComment: open a file before removing its comments.",
			);
			return;
		}
		if (this.client === undefined || this.state !== "running") {
			void vscode.window.showWarningMessage(
				"OComment: the server is not running.",
			);
			return;
		}
		await vscode.commands.executeCommand(
			"ocomment.fixDocument",
			editor.document.uri.toString(),
		);
	}

	async dispose(): Promise<void> {
		await this.stop();
		for (const disposable of this.disposables.splice(0)) {
			disposable.dispose();
		}
	}
}

let extension: OComment | undefined;

export async function activate(
	context: vscode.ExtensionContext,
): Promise<void> {
	extension = new OComment(context);
	await extension.start();
}

export async function deactivate(): Promise<void> {
	const current = extension;
	extension = undefined;
	await current?.dispose();
}
